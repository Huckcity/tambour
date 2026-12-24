//! Multi-Hoop Splitter for oversized designs (e.g. 280×180 mm jacket backs into 130×180 mm hoops).
//!
//! Computes an optimal overlapping tile grid using each hoop's usable stitch area
//! (`target_hoop - 8.0 mm` total margin), partitions stitch runs cleanly without cutting
//! mid-stitch, re-centers each tile into `(0, 0)`, emits two crisp stitched alignment
//! registration crosses (`+`, 6.0 mm arms) in every shared overlap margin, and recomputes
//! per-tile metrics, color stops, and density diagnostics.

use tambour_model::{
    BBox, CompiledPlan, CompiledStitch, HoopSpec, HoopTile, Point, StitchOp, TambourError,
    TambourResult,
};

use crate::density;
use crate::underlay;

/// Total margin subtracted from hoop width and height (4.0 mm clearance on every side).
const HOOP_MARGIN_MM: f64 = 8.0;
/// Full length of each arm of a registration alignment cross `+` (mm; ±3.0 mm from center).
const REG_CROSS_ARM_MM: f64 = 6.0;

#[derive(Debug, Clone)]
struct ExtractedRun {
    thread_index: usize,
    object_index: Option<usize>,
    stitches: Vec<CompiledStitch>,
    bounds: BBox,
}

#[derive(Debug, Clone, Copy)]
struct TileWindow {
    row: usize,
    col: usize,
    cx: f64,
    cy: f64,
    usable_w: f64,
    usable_h: f64,
}

impl TileWindow {
    fn usable_box(&self) -> BBox {
        let hw = self.usable_w * 0.5;
        let hh = self.usable_h * 0.5;
        BBox::new(self.cx - hw, self.cy - hh, self.cx + hw, self.cy + hh)
    }

    fn contains_bbox(&self, b: BBox) -> bool {
        let u = self.usable_box();
        b.min_x >= u.min_x - 1e-4
            && b.max_x <= u.max_x + 1e-4
            && b.min_y >= u.min_y - 1e-4
            && b.max_y <= u.max_y + 1e-4
    }

    fn center(&self) -> Point {
        Point::new(self.cx, self.cy)
    }
}

/// Partition `plan` into overlapping `target_hoop` tiles with stitched `+` registration marks.
pub fn split_multi_hoop(
    plan: &CompiledPlan,
    target_hoop: &HoopSpec,
    overlap_mm: f64,
) -> TambourResult<Vec<HoopTile>> {
    if !overlap_mm.is_finite() || overlap_mm < 0.0 {
        return Err(TambourError::InvalidInput(format!(
            "overlap_mm must be finite and non-negative (got {overlap_mm})"
        )));
    }

    let usable_w = target_hoop.width_mm - HOOP_MARGIN_MM;
    let usable_h = target_hoop.height_mm - HOOP_MARGIN_MM;
    if usable_w <= 12.0 || usable_h <= 12.0 {
        return Err(TambourError::InvalidInput(format!(
            "target hoop '{} ({}×{} mm)' is too small after {HOOP_MARGIN_MM} mm margin",
            target_hoop.name, target_hoop.width_mm, target_hoop.height_mm
        )));
    }

    let runs = extract_continuous_runs(&plan.stitches);
    let mut design_bounds = BBox::empty();
    for r in &runs {
        design_bounds = design_bounds.union(r.bounds);
    }

    // Empty plan -> single empty tile.
    if runs.is_empty() || design_bounds.is_empty() {
        let mut single = CompiledPlan::empty(plan.title.clone(), target_hoop.clone(), plan.fabric);
        single.palette = plan.palette.clone();
        single.stitches.push(CompiledStitch::end(0.0, 0.0));
        density::analyze_density(&mut single);
        return Ok(vec![HoopTile {
            index: 0,
            label: "Hoop 1".into(),
            row: 0,
            col: 0,
            offset_x: 0.0,
            offset_y: 0.0,
            registration_marks: Vec::new(),
            hoop: target_hoop.clone(),
            plan: single,
        }]);
    }

    let max_overlap = (usable_w.min(usable_h) * 0.40).max(6.0);
    let overlap = overlap_mm.clamp(6.0, max_overlap);

    let design_w = design_bounds.width();
    let design_h = design_bounds.height();
    let center = design_bounds.center();

    // Compute optimal grid dimensions (cols × rows) covering design_bounds with >= overlap.
    let stride_x = (usable_w - overlap).max(10.0);
    let stride_y = (usable_h - overlap).max(10.0);

    let cols = if design_w <= usable_w + 1e-4 {
        1
    } else {
        1 + ((design_w - usable_w) / stride_x).ceil() as usize
    };
    let rows = if design_h <= usable_h + 1e-4 {
        1
    } else {
        1 + ((design_h - usable_h) / stride_y).ceil() as usize
    };

    // Distribute tile centers evenly across the design so outer margins are balanced and
    // adjacent tile overlaps are guaranteed >= overlap.
    let col_centers = distribute_centers(
        design_bounds.min_x,
        design_bounds.max_x,
        usable_w,
        cols,
        center.x,
    );
    let row_centers = distribute_centers(
        design_bounds.min_y,
        design_bounds.max_y,
        usable_h,
        rows,
        center.y,
    );

    let mut windows: Vec<TileWindow> = Vec::with_capacity(rows * cols);
    for (r, &cy) in row_centers.iter().enumerate() {
        for (c, &cx) in col_centers.iter().enumerate() {
            windows.push(TileWindow {
                row: r,
                col: c,
                cx,
                cy,
                usable_w,
                usable_h,
            });
        }
    }

    // Partition runs across tiles without cutting mid-stitch.
    let mut tile_buckets: Vec<Vec<ExtractedRun>> = vec![Vec::new(); windows.len()];

    for run in runs {
        // 1. If the entire run fits intact inside at least one tile's usable box, assign it
        //    atomically to the containing tile whose center is closest to the run's center.
        let run_center = run.bounds.center();
        let mut best_whole: Option<(usize, f64)> = None;
        for (ti, win) in windows.iter().enumerate() {
            if win.contains_bbox(run.bounds) {
                let d = win.center().dist_sq(run_center);
                if best_whole.is_none_or(|(_, bd)| d < bd) {
                    best_whole = Some((ti, d));
                }
            }
        }
        if let Some((ti, _)) = best_whole {
            tile_buckets[ti].push(run);
            continue;
        }

        // 2. Monolithic run spans wider/taller than a single hoop: assign each stitch vertex
        //    to its nearest covering tile, splitting into clean whole-stitch sub-runs at tile
        //    boundaries (never cutting a single stitch midpoint!).
        let mut cur_tile: Option<usize> = None;
        let mut cur_stitches: Vec<CompiledStitch> = Vec::new();
        let mut cur_bounds = BBox::empty();

        for s in run.stitches {
            let p = s.point();
            let ti = pick_best_tile_for_point(p, &windows, cur_tile);
            if cur_tile != Some(ti) {
                if let Some(prev_ti) = cur_tile
                    && !cur_stitches.is_empty()
                {
                    tile_buckets[prev_ti].push(ExtractedRun {
                        thread_index: run.thread_index,
                        object_index: run.object_index,
                        stitches: std::mem::take(&mut cur_stitches),
                        bounds: cur_bounds,
                    });
                }
                cur_tile = Some(ti);
                cur_bounds = BBox::empty();
            }
            cur_bounds.include(p);
            cur_stitches.push(s);
        }

        if let Some(last_ti) = cur_tile
            && !cur_stitches.is_empty()
        {
            tile_buckets[last_ti].push(ExtractedRun {
                thread_index: run.thread_index,
                object_index: run.object_index,
                stitches: cur_stitches,
                bounds: cur_bounds,
            });
        }
    }

    // Determine which tiles are non-empty so we only emit alignment crosses between active tiles.
    let active: Vec<bool> = tile_buckets.iter().map(|b| !b.is_empty()).collect();

    // Compute two crisp alignment crosses (+) in world coordinates for every shared seam
    // between adjacent active tiles.
    let mut tile_marks_world: Vec<Vec<Point>> = vec![Vec::new(); windows.len()];
    let half_arm = REG_CROSS_ARM_MM * 0.5;

    for r in 0..rows {
        for c in 0..cols {
            let idx_a = r * cols + c;
            if !active[idx_a] {
                continue;
            }
            let wa = windows[idx_a];
            let ba = wa.usable_box();

            // Horizontal neighbor (r, c + 1)
            if c + 1 < cols {
                let idx_b = r * cols + (c + 1);
                if active[idx_b] {
                    let wb = windows[idx_b];
                    let bb = wb.usable_box();
                    let ov_x0 = ba.min_x.max(bb.min_x);
                    let ov_x1 = ba.max_x.min(bb.max_x);
                    let mid_x = 0.5 * (ov_x0 + ov_x1);
                    let y_margin = (half_arm + 2.5).min(usable_h * 0.25);
                    let y_top = (ba.max_y - y_margin).min(bb.max_y - y_margin);
                    let y_bot = (ba.min_y + y_margin).max(bb.min_y + y_margin);

                    let m1 = Point::new(mid_x, y_top);
                    let m2 = Point::new(mid_x, y_bot);
                    push_unique_mark(&mut tile_marks_world[idx_a], m1);
                    push_unique_mark(&mut tile_marks_world[idx_a], m2);
                    push_unique_mark(&mut tile_marks_world[idx_b], m1);
                    push_unique_mark(&mut tile_marks_world[idx_b], m2);
                }
            }

            // Vertical neighbor (r + 1, c)
            if r + 1 < rows {
                let idx_b = (r + 1) * cols + c;
                if active[idx_b] {
                    let wb = windows[idx_b];
                    let bb = wb.usable_box();
                    let ov_y0 = ba.min_y.max(bb.min_y);
                    let ov_y1 = ba.max_y.min(bb.max_y);
                    let mid_y = 0.5 * (ov_y0 + ov_y1);
                    let x_margin = (half_arm + 2.5).min(usable_w * 0.25);
                    let x_left = (ba.min_x + x_margin).max(bb.min_x + x_margin);
                    let x_right = (ba.max_x - x_margin).min(bb.max_x - x_margin);

                    let m1 = Point::new(x_left, mid_y);
                    let m2 = Point::new(x_right, mid_y);
                    push_unique_mark(&mut tile_marks_world[idx_a], m1);
                    push_unique_mark(&mut tile_marks_world[idx_a], m2);
                    push_unique_mark(&mut tile_marks_world[idx_b], m1);
                    push_unique_mark(&mut tile_marks_world[idx_b], m2);
                }
            }
        }
    }

    // Assemble final centered HoopTiles with stitched registration crosses and freshly analyzed metrics.
    let mut tiles = Vec::new();
    for (ti, win) in windows.iter().enumerate() {
        if !active[ti] {
            continue;
        }
        let tile_index = tiles.len();
        let label = if rows == 1 && cols == 1 {
            "Hoop 1".to_string()
        } else {
            format!("Hoop {} (R{}C{})", tile_index + 1, win.row + 1, win.col + 1)
        };

        let local_marks: Vec<Point> = tile_marks_world[ti]
            .iter()
            .map(|&m| Point::new(m.x - win.cx, m.y - win.cy))
            .collect();

        let mut tile_plan = CompiledPlan::empty(
            format!("{} — {label}", plan.title),
            target_hoop.clone(),
            plan.fabric,
        );
        tile_plan.palette = plan.palette.clone();

        build_tile_stitches(
            &tile_buckets[ti],
            win.cx,
            win.cy,
            &local_marks,
            &mut tile_plan.stitches,
        );
        density::analyze_density(&mut tile_plan);

        tiles.push(HoopTile {
            index: tile_index,
            label,
            row: win.row,
            col: win.col,
            offset_x: win.cx,
            offset_y: win.cy,
            registration_marks: local_marks,
            hoop: target_hoop.clone(),
            plan: tile_plan,
        });
    }

    Ok(tiles)
}

fn distribute_centers(
    min_v: f64,
    max_v: f64,
    usable: f64,
    count: usize,
    fallback_center: f64,
) -> Vec<f64> {
    if count <= 1 {
        return vec![fallback_center];
    }
    let first = min_v + usable * 0.5;
    let last = max_v - usable * 0.5;
    if last <= first + 1e-6 {
        return vec![fallback_center; count];
    }
    let step = (last - first) / (count - 1) as f64;
    (0..count).map(|i| first + i as f64 * step).collect()
}

fn push_unique_mark(list: &mut Vec<Point>, mark: Point) {
    if !list.iter().any(|p| p.dist(mark) < 1.0) {
        list.push(mark);
    }
}

/// Extract continuous normal-stitch runs from a `CompiledPlan` (breaking at ColorChange/Trim/Jump).
fn extract_continuous_runs(stitches: &[CompiledStitch]) -> Vec<ExtractedRun> {
    let mut runs: Vec<ExtractedRun> = Vec::new();
    let mut thread_index = 0usize;
    let mut cur: Vec<CompiledStitch> = Vec::new();
    let mut cur_obj: Option<usize> = None;
    let mut cur_bounds = BBox::empty();

    let flush = |runs: &mut Vec<ExtractedRun>,
                 cur: &mut Vec<CompiledStitch>,
                 cur_bounds: &mut BBox,
                 thread_index: usize,
                 cur_obj: Option<usize>| {
        if !cur.is_empty() {
            runs.push(ExtractedRun {
                thread_index,
                object_index: cur_obj,
                stitches: std::mem::take(cur),
                bounds: *cur_bounds,
            });
            *cur_bounds = BBox::empty();
        }
    };

    for &s in stitches {
        match s.op {
            StitchOp::ColorChange { thread_index: ti } => {
                flush(&mut runs, &mut cur, &mut cur_bounds, thread_index, cur_obj);
                thread_index = ti;
            }
            StitchOp::Jump | StitchOp::Trim | StitchOp::Stop | StitchOp::End => {
                flush(&mut runs, &mut cur, &mut cur_bounds, thread_index, cur_obj);
            }
            StitchOp::Normal => {
                if cur.is_empty() {
                    cur_obj = s.object_index;
                }
                cur_bounds.include(s.point());
                cur.push(s);
            }
        }
    }
    flush(&mut runs, &mut cur, &mut cur_bounds, thread_index, cur_obj);
    runs
}

/// Choose the best covering tile for a point, preferring `sticky` if it still contains `p`
/// inside its usable box (minimizes unnecessary back-and-forth tile splits in overlap zones!).
fn pick_best_tile_for_point(p: Point, windows: &[TileWindow], sticky: Option<usize>) -> usize {
    if let Some(st) = sticky {
        let u = windows[st].usable_box();
        // Keep current tile while point stays comfortably inside its usable region.
        if u.contains(p) {
            return st;
        }
    }
    // Prefer a tile whose usable box strictly contains `p`, picking nearest center.
    let mut best_inside: Option<(usize, f64)> = None;
    let mut best_any = (0usize, f64::INFINITY);
    for (ti, win) in windows.iter().enumerate() {
        let d = win.center().dist_sq(p);
        if d < best_any.1 {
            best_any = (ti, d);
        }
        if win.usable_box().contains(p) && best_inside.is_none_or(|(_, bd)| d < bd) {
            best_inside = Some((ti, d));
        }
    }
    best_inside.map_or(best_any.0, |(ti, _)| ti)
}

/// Shift a tile's runs into hoop-local `(0, 0)` coordinates, emit clean transitions,
/// and stitch 6.0 mm `+` alignment registration crosses in the overlap margin.
fn build_tile_stitches(
    runs: &[ExtractedRun],
    offset_x: f64,
    offset_y: f64,
    local_marks: &[Point],
    out: &mut Vec<CompiledStitch>,
) {
    let mut current_thread: Option<usize> = None;
    let mut last_pt: Option<Point> = None;
    let mut prev_pt: Option<Point> = None;
    let mut last_obj: Option<usize> = None;

    for run in runs {
        if run.stitches.is_empty() {
            continue;
        }
        let first_p = Point::new(run.stitches[0].x - offset_x, run.stitches[0].y - offset_y);

        if current_thread != Some(run.thread_index) {
            if let Some(lp) = last_pt {
                if let Some(pp) = prev_pt {
                    underlay::emit_tie_off(pp, lp, last_obj, false, out);
                }
                let tp = out.last().map_or(lp, |s| s.point());
                out.push(CompiledStitch::trim(tp.x, tp.y, last_obj));
            }
            let cc_pos = out.last().map_or(Point::new(0.0, 0.0), |s| s.point());
            out.push(CompiledStitch::color_change(
                cc_pos.x,
                cc_pos.y,
                run.thread_index,
            ));
            current_thread = Some(run.thread_index);
            out.push(CompiledStitch::jump(first_p.x, first_p.y, run.object_index));
        } else if let Some(lp) = last_pt {
            let gap = lp.dist(first_p);
            if gap >= 2.0 {
                if let Some(pp) = prev_pt {
                    underlay::emit_tie_off(pp, lp, last_obj, false, out);
                }
                let tp = out.last().map_or(lp, |s| s.point());
                if gap > 3.5 {
                    out.push(CompiledStitch::trim(tp.x, tp.y, last_obj));
                }
                out.push(CompiledStitch::jump(first_p.x, first_p.y, run.object_index));
            }
        }

        for s in &run.stitches {
            out.push(CompiledStitch::normal(
                s.x - offset_x,
                s.y - offset_y,
                s.object_index,
                s.is_underlay,
            ));
        }

        let mut normals = out.iter().rev().filter(|s| s.op == StitchOp::Normal);
        last_pt = normals.next().map(|s| s.point());
        prev_pt = normals.next().map(|s| s.point());
        last_obj = run.object_index;
    }

    // Stitch crisp 6.0 mm (+) alignment registration crosses on the final color stop.
    if !local_marks.is_empty() {
        let half = REG_CROSS_ARM_MM * 0.5;
        for &m in local_marks {
            if let Some(lp) = last_pt {
                if let Some(pp) = prev_pt {
                    underlay::emit_tie_off(pp, lp, last_obj, false, out);
                }
                let tp = out.last().map_or(lp, |s| s.point());
                out.push(CompiledStitch::trim(tp.x, tp.y, last_obj));
            }

            let left = Point::new(m.x - half, m.y);
            let right = Point::new(m.x + half, m.y);
            let top = Point::new(m.x, m.y + half);
            let bot = Point::new(m.x, m.y - half);

            // Jump to left arm, tie-in, stitch horizontal bar left -> center -> right,
            // return to center, stitch vertical bar center -> top -> center -> bottom -> center, tie-off.
            out.push(CompiledStitch::jump(left.x, left.y, None));
            let cross_pts = [
                left,
                Point::new(m.x - half * 0.5, m.y),
                m,
                Point::new(m.x + half * 0.5, m.y),
                right,
                Point::new(m.x + half * 0.5, m.y),
                m,
                Point::new(m.x, m.y + half * 0.5),
                top,
                Point::new(m.x, m.y + half * 0.5),
                m,
                Point::new(m.x, m.y - half * 0.5),
                bot,
                Point::new(m.x, m.y - half * 0.5),
                m,
            ];
            underlay::emit_tie_in(cross_pts[0], cross_pts[1], None, false, out);
            for &p in cross_pts.iter().skip(1) {
                out.push(CompiledStitch::normal(p.x, p.y, None, false));
            }
            let n = cross_pts.len();
            prev_pt = Some(cross_pts[n - 2]);
            last_pt = Some(cross_pts[n - 1]);
            last_obj = None;
        }
    }

    if let Some(lp) = last_pt {
        if let Some(pp) = prev_pt {
            underlay::emit_tie_off(pp, lp, last_obj, false, out);
        }
        let end_p = out.last().map_or(lp, |s| s.point());
        out.push(CompiledStitch::trim(end_p.x, end_p.y, last_obj));
        out.push(CompiledStitch::end(end_p.x, end_p.y));
    } else {
        out.push(CompiledStitch::end(0.0, 0.0));
    }
}
