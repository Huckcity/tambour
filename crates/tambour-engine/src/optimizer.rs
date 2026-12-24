//! Z-order-safe sequence optimizer, smart jump/trim transition emitter, and color-stop builder.
//!
//! `optimize_sequence` builds a bounding-box overlap dependency DAG across objects so stacked
//! layers never invert z-order, while aggressively merging non-overlapping same-color objects
//! to minimize thread changes and ordering objects within each color stop by nearest endpoint.

use std::collections::HashMap;
use tambour_model::{
    BBox, ColorStopSummary, CompiledStitch, Point, StitchOp, TambourDocument, ThreadColor,
};

use crate::StitchRun;
use crate::underlay;

/// Compiled runs ready to be sequenced into machine commands for one object/sub-object.
#[derive(Debug, Clone)]
pub struct CompiledObjectRuns {
    pub object_index: usize,
    pub thread_index: usize,
    pub trim_after: bool,
    pub lock_stitches: bool,
    pub runs: Vec<StitchRun>,
}

/// Optimize object stitching order to minimize color changes and travel distance while
/// strictly respecting z-order dependencies between overlapping bounding boxes.
pub fn optimize_sequence(doc: &TambourDocument) -> TambourDocument {
    let n = doc.objects.len();
    if n <= 1 {
        return doc.clone();
    }

    // Precompute expanded bounding boxes and approximate center anchor for each object.
    let bboxes: Vec<BBox> = doc
        .objects
        .iter()
        .map(|o| {
            if o.visible {
                o.geometry.approx_bounds().expand(0.5)
            } else {
                BBox::empty()
            }
        })
        .collect();
    let anchors: Vec<Point> = bboxes.iter().map(BBox::center).collect();

    // Build z-order DAG: edge i -> j whenever i < j and visible bboxes overlap.
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_degree: Vec<usize> = vec![0; n];

    for i in 0..n {
        if !doc.objects[i].visible || bboxes[i].is_empty() {
            continue;
        }
        for j in (i + 1)..n {
            if !doc.objects[j].visible || bboxes[j].is_empty() {
                continue;
            }
            if bboxes_overlap(bboxes[i], bboxes[j]) {
                adj[i].push(j);
                in_degree[j] += 1;
            }
        }
    }

    // Track remaining unscheduled objects per thread_id so we can prefer completing colors
    // that have no blocked descendants before opening a color split across layers.
    let mut remaining_by_color: HashMap<&str, usize> = HashMap::new();
    for obj in &doc.objects {
        if obj.visible {
            *remaining_by_color
                .entry(obj.thread_id.as_str())
                .or_insert(0) += 1;
        }
    }

    let mut ready: Vec<usize> = (0..n).filter(|&i| in_degree[i] == 0).collect();
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut current_thread: Option<&str> = None;
    let mut cursor = Point::new(0.0, 0.0);

    while !ready.is_empty() {
        // Pick invisible ready objects immediately without affecting color state.
        if let Some(pos) = ready.iter().position(|&i| !doc.objects[i].visible) {
            let idx = ready.swap_remove(pos);
            order.push(idx);
            for &nxt in &adj[idx] {
                in_degree[nxt] -= 1;
                if in_degree[nxt] == 0 {
                    ready.push(nxt);
                }
            }
            continue;
        }

        // 1. If any ready object matches current_thread, pick the nearest one to cursor!
        let chosen_pos = if let Some(cur_tid) = current_thread
            && ready
                .iter()
                .any(|&i| doc.objects[i].thread_id.as_str() == cur_tid)
        {
            let mut best_pos = 0usize;
            let mut best_dist = f64::INFINITY;
            for (pos, &idx) in ready.iter().enumerate() {
                if doc.objects[idx].thread_id.as_str() == cur_tid {
                    let d = cursor.dist_sq(anchors[idx]);
                    if d < best_dist {
                        best_dist = d;
                        best_pos = pos;
                    }
                }
            }
            best_pos
        } else {
            // 2. Switching thread color: score each ready color to minimize total future changes.
            let mut ready_count_by_color: HashMap<&str, usize> = HashMap::new();
            let mut min_idx_by_color: HashMap<&str, usize> = HashMap::new();
            let mut unlocks_by_color: HashMap<&str, usize> = HashMap::new();

            for &idx in &ready {
                let tid = doc.objects[idx].thread_id.as_str();
                *ready_count_by_color.entry(tid).or_insert(0) += 1;
                min_idx_by_color
                    .entry(tid)
                    .and_modify(|m| *m = (*m).min(idx))
                    .or_insert(idx);
                *unlocks_by_color.entry(tid).or_insert(0) += adj[idx].len();
            }

            // Pick the color that:
            // (a) has zero blocked instances left (so it finishes completely in one stop),
            // (b) otherwise unlocks the most blocked objects / has largest ready cluster,
            // (c) breaks ties by earliest original index (respects author's layer rhythm).
            let best_color = ready_count_by_color
                .iter()
                .max_by_key(|&(&tid, &r_cnt)| {
                    let total_rem = remaining_by_color.get(tid).copied().unwrap_or(r_cnt);
                    let finishes_cleanly = usize::from(r_cnt >= total_rem);
                    let unlocks = unlocks_by_color.get(tid).copied().unwrap_or(0);
                    let neg_min_idx = usize::MAX - min_idx_by_color.get(tid).copied().unwrap_or(0);
                    (finishes_cleanly, unlocks > 0, r_cnt, neg_min_idx)
                })
                .map(|(&tid, _)| tid)
                .unwrap_or_else(|| doc.objects[ready[0]].thread_id.as_str());

            // Within the chosen color, pick nearest object to cursor (or earliest index on first pick).
            let mut best_pos = 0usize;
            let mut best_score = (f64::INFINITY, usize::MAX);
            for (pos, &idx) in ready.iter().enumerate() {
                if doc.objects[idx].thread_id.as_str() == best_color {
                    let dist = if current_thread.is_none() {
                        0.0
                    } else {
                        cursor.dist_sq(anchors[idx])
                    };
                    let score = (dist, idx);
                    if score.0 < best_score.0 - 1e-6
                        || ((score.0 - best_score.0).abs() <= 1e-6 && score.1 < best_score.1)
                    {
                        best_score = score;
                        best_pos = pos;
                    }
                }
            }
            best_pos
        };

        let idx = ready.swap_remove(chosen_pos);
        order.push(idx);
        let tid = doc.objects[idx].thread_id.as_str();
        current_thread = Some(tid);
        cursor = anchors[idx];
        if let Some(c) = remaining_by_color.get_mut(tid) {
            *c = c.saturating_sub(1);
        }

        for &nxt in &adj[idx] {
            in_degree[nxt] -= 1;
            if in_degree[nxt] == 0 {
                ready.push(nxt);
            }
        }
    }

    let mut out = doc.clone();
    out.objects = order.into_iter().map(|i| doc.objects[i].clone()).collect();
    out
}

fn bboxes_overlap(a: BBox, b: BBox) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a.min_x <= b.max_x && b.min_x <= a.max_x && a.min_y <= b.max_y && b.min_y <= a.max_y
}

/// Emit compiled machine stitches with smart color changes, tie-in/tie-off lock stitches,
/// short travel connections (< 2.0 mm), trims (if `trim_after` or > 3.5 mm), and jumps.
pub fn emit_plan_stitches(objects: &[CompiledObjectRuns], out: &mut Vec<CompiledStitch>) {
    let mut current_thread: Option<usize> = None;
    let mut last_pt: Option<Point> = None;
    let mut prev_pt: Option<Point> = None;
    let mut last_obj_idx: Option<usize> = None;
    let mut last_is_underlay = false;
    let mut last_lock_end = false;
    let mut last_trim_after = false;
    let mut tied_off = false;

    for obj in objects {
        for run in &obj.runs {
            if run.points.is_empty() {
                continue;
            }
            let start = run.points[0];
            let obj_idx = Some(obj.object_index);
            let need_color_change = current_thread != Some(obj.thread_index);

            if need_color_change {
                // Close out previous color stop cleanly with tie-off and trim.
                if let Some(lp) = last_pt {
                    if last_lock_end
                        && !tied_off
                        && let Some(pp) = prev_pt
                    {
                        underlay::emit_tie_off(pp, lp, last_obj_idx, last_is_underlay, out);
                        if let Some(s) = out.last() {
                            last_pt = Some(s.point());
                        }
                    }
                    let trim_pos = last_pt.unwrap_or(lp);
                    out.push(CompiledStitch::trim(trim_pos.x, trim_pos.y, last_obj_idx));
                }

                let cc_pos = last_pt.unwrap_or(Point::new(0.0, 0.0));
                out.push(CompiledStitch::color_change(
                    cc_pos.x,
                    cc_pos.y,
                    obj.thread_index,
                ));
                current_thread = Some(obj.thread_index);

                // Jump to the start of the first run in the new color stop.
                out.push(CompiledStitch::jump(start.x, start.y, obj_idx));
                emit_run_body(
                    run,
                    obj_idx,
                    run.lock_start || obj.lock_stitches,
                    false,
                    out,
                );
                update_cursor(out, &mut prev_pt, &mut last_pt);
                last_obj_idx = obj_idx;
                last_is_underlay = run.is_underlay;
                last_lock_end = run.lock_end || obj.lock_stitches;
                last_trim_after = obj.trim_after;
                tied_off = false;
            } else {
                // Same thread color: choose continuous join, short travel (< 2.0 mm), or Trim+Jump.
                let lp = last_pt.unwrap_or(start);
                let gap = lp.dist(start);

                if gap < 0.05 {
                    // Already at exact needle position: continue seamlessly without duplicate point.
                    emit_run_body(run, obj_idx, false, true, out);
                } else if gap < 2.0 {
                    // Short same-color hop (< 2.0 mm): connect directly with a short travel stitch.
                    emit_run_body(run, obj_idx, false, false, out);
                } else {
                    // Longer hop (>= 2.0 mm): Tie-Off -> Trim (if trim_after or > 3.5 mm) -> Jump -> Tie-In.
                    if last_lock_end
                        && !tied_off
                        && let Some(pp) = prev_pt
                    {
                        underlay::emit_tie_off(pp, lp, last_obj_idx, last_is_underlay, out);
                        if let Some(s) = out.last() {
                            last_pt = Some(s.point());
                        }
                    }
                    let cur_lp = last_pt.unwrap_or(lp);
                    if last_trim_after || gap > 3.5 {
                        out.push(CompiledStitch::trim(cur_lp.x, cur_lp.y, last_obj_idx));
                    }
                    out.push(CompiledStitch::jump(start.x, start.y, obj_idx));
                    emit_run_body(
                        run,
                        obj_idx,
                        run.lock_start || obj.lock_stitches,
                        false,
                        out,
                    );
                }

                update_cursor(out, &mut prev_pt, &mut last_pt);
                last_obj_idx = obj_idx;
                last_is_underlay = run.is_underlay;
                last_lock_end = run.lock_end || obj.lock_stitches;
                last_trim_after = obj.trim_after;
                tied_off = false;
            }
        }
    }

    // Final tie-off, trim, and machine End command.
    if let Some(lp) = last_pt {
        if last_lock_end
            && !tied_off
            && let Some(pp) = prev_pt
        {
            underlay::emit_tie_off(pp, lp, last_obj_idx, last_is_underlay, out);
            if let Some(s) = out.last() {
                last_pt = Some(s.point());
            }
        }
        let end_pos = last_pt.unwrap_or(lp);
        if last_trim_after {
            out.push(CompiledStitch::trim(end_pos.x, end_pos.y, last_obj_idx));
        }
        out.push(CompiledStitch::end(end_pos.x, end_pos.y));
    } else {
        out.push(CompiledStitch::end(0.0, 0.0));
    }
}

fn emit_run_body(
    run: &StitchRun,
    obj_idx: Option<usize>,
    with_tie_in: bool,
    skip_first: bool,
    out: &mut Vec<CompiledStitch>,
) {
    if run.points.is_empty() {
        return;
    }
    if skip_first {
        for &p in run.points.iter().skip(1) {
            out.push(CompiledStitch::normal(p.x, p.y, obj_idx, run.is_underlay));
        }
        return;
    }

    if with_tie_in && run.points.len() >= 2 {
        underlay::emit_tie_in(run.points[0], run.points[1], obj_idx, run.is_underlay, out);
        for &p in run.points.iter().skip(1) {
            out.push(CompiledStitch::normal(p.x, p.y, obj_idx, run.is_underlay));
        }
    } else {
        for &p in &run.points {
            out.push(CompiledStitch::normal(p.x, p.y, obj_idx, run.is_underlay));
        }
    }
}

fn update_cursor(out: &[CompiledStitch], prev_pt: &mut Option<Point>, last_pt: &mut Option<Point>) {
    let mut normals = out
        .iter()
        .rev()
        .filter(|s| matches!(s.op, StitchOp::Normal));
    *last_pt = normals.next().map(|s| s.point());
    *prev_pt = normals.next().map(|s| s.point());
}

/// Build accurate per-color-stop production summaries from compiled stitches and palette.
pub fn build_color_stops(
    stitches: &[CompiledStitch],
    palette: &[ThreadColor],
) -> Vec<ColorStopSummary> {
    let fallback_palette = if palette.is_empty() {
        ThreadColor::default_palette()
    } else {
        Vec::new()
    };
    let active_palette = if palette.is_empty() {
        &fallback_palette
    } else {
        palette
    };
    let resolve_thread = |idx: usize| -> ThreadColor {
        active_palette
            .get(idx)
            .cloned()
            .or_else(|| active_palette.first().cloned())
            .unwrap_or_else(|| ThreadColor::from_rgb("t_default", "Default Thread", 30, 30, 30))
    };

    struct OpenStop {
        thread_index: usize,
        stitch_count: usize,
        trim_count: usize,
        thread_mm: f64,
        start_stitch: usize,
        end_stitch: usize,
    }

    let mut stops: Vec<OpenStop> = Vec::new();
    let mut prev_pos: Option<Point> = None;

    for (idx, s) in stitches.iter().enumerate() {
        match s.op {
            StitchOp::ColorChange { thread_index } => {
                if let Some(last) = stops.last_mut()
                    && last.stitch_count == 0
                {
                    // Replace an empty preceding color change cleanly.
                    last.thread_index = thread_index;
                    last.start_stitch = idx;
                    last.end_stitch = idx;
                    prev_pos = Some(s.point());
                    continue;
                }
                stops.push(OpenStop {
                    thread_index,
                    stitch_count: 0,
                    trim_count: 0,
                    thread_mm: 0.0,
                    start_stitch: idx,
                    end_stitch: idx,
                });
                prev_pos = Some(s.point());
            }
            StitchOp::Normal => {
                if stops.is_empty() {
                    stops.push(OpenStop {
                        thread_index: 0,
                        stitch_count: 0,
                        trim_count: 0,
                        thread_mm: 0.0,
                        start_stitch: idx,
                        end_stitch: idx,
                    });
                }
                let cur = stops.last_mut().unwrap();
                cur.stitch_count += 1;
                cur.end_stitch = idx;
                let p = s.point();
                if let Some(pr) = prev_pos {
                    cur.thread_mm += pr.dist(p);
                }
                prev_pos = Some(p);
            }
            StitchOp::Jump => {
                if let Some(cur) = stops.last_mut() {
                    cur.end_stitch = idx;
                }
                prev_pos = Some(s.point());
            }
            StitchOp::Trim => {
                if let Some(cur) = stops.last_mut() {
                    cur.trim_count += 1;
                    cur.end_stitch = idx;
                }
            }
            StitchOp::Stop | StitchOp::End => {}
        }
    }

    stops
        .into_iter()
        .filter(|st| st.stitch_count > 0)
        .enumerate()
        .map(|(stop_index, st)| ColorStopSummary {
            stop_index,
            thread: resolve_thread(st.thread_index),
            stitch_count: st.stitch_count,
            trim_count: st.trim_count,
            thread_length_m: (st.thread_mm / 1000.0) * 1.18,
            start_stitch: st.start_stitch,
            end_stitch: st.end_stitch,
        })
        .collect()
}
