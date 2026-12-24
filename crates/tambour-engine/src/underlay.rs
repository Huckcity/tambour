//! Underlay stitch generators and machine-safe tie-in / tie-off lock stitches.
//!
//! Supports all `UnderlayKind` variants (`CenterRun`, `EdgeRun`, `ZigZag`, `DoubleZigZag`,
//! `Tatami`, `Contour`) for both Satin columns and Fill polygons, always tagging emitted
//! stitches with `is_underlay = true` and respecting interior holes.

use tambour_model::{CompiledStitch, Point, StitchParams, UnderlayKind};

use crate::StitchRun;
use crate::poly::{
    PolyWithHoles, clamp_stitch_lengths, ensure_ccw, extract_sdf_contours, inset_polygon,
    offset_ring_miter, resample_closed_ring, resample_polyline, resample_uniform,
    route_interior_path, scanline_intervals,
};
use crate::satin::SyncedRails;

/// Compile all configured underlay passes for a synchronized satin column.
pub fn compile_satin_underlay(synced: &SyncedRails, params: &StitchParams) -> Vec<StitchRun> {
    if params.underlay.is_empty() {
        return Vec::new();
    }
    let avg_width = synced.average_width();
    let total_len = synced.left_len().max(synced.right_len());
    if total_len < 0.8 || avg_width < 0.5 {
        return Vec::new();
    }

    let mut runs: Vec<StitchRun> = Vec::new();

    for &kind in &params.underlay {
        let pass_pts = match kind {
            UnderlayKind::None => Vec::new(),
            UnderlayKind::CenterRun => build_satin_center_run(synced, total_len),
            UnderlayKind::EdgeRun => build_satin_edge_run(synced, avg_width, total_len, false),
            UnderlayKind::Contour => build_satin_edge_run(synced, avg_width, total_len, true),
            UnderlayKind::ZigZag => build_satin_zigzag(synced, avg_width, total_len, params, false),
            UnderlayKind::DoubleZigZag => {
                build_satin_zigzag(synced, avg_width, total_len, params, true)
            }
            UnderlayKind::Tatami => {
                build_satin_tatami_underlay(synced, avg_width, total_len, params)
            }
        };

        let clamped = clamp_stitch_lengths(
            &pass_pts,
            params.min_stitch_mm.clamp(0.25, 1.5),
            params.max_stitch_mm.clamp(3.0, 12.0),
        );
        if clamped.len() < 2 {
            continue;
        }

        // Orient consecutive underlay passes head-to-tail to minimize travel jumps.
        let mut pts = clamped;
        if let Some(prev_end) = runs.last().and_then(|r| r.points.last().copied()) {
            let d_start = prev_end.dist(pts[0]);
            let d_end = prev_end.dist(*pts.last().unwrap());
            if d_end + 0.5 < d_start {
                pts.reverse();
            }
        }

        runs.push(StitchRun {
            points: pts,
            is_underlay: true,
            lock_start: runs.is_empty() && params.lock_stitches,
            lock_end: false,
        });
    }

    runs
}

fn build_satin_center_run(synced: &SyncedRails, total_len: f64) -> Vec<Point> {
    let margin = if synced.is_closed {
        0.0
    } else {
        (0.5 / total_len).min(0.15)
    };
    let samples = ((total_len / 1.5).ceil() as usize).clamp(4, 240);
    let mut center = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let u = margin + (1.0 - 2.0 * margin) * (i as f64 / samples as f64);
        let (l, r) = synced.sample_pair_at_fraction(u);
        center.push(l.lerp(r, 0.5));
    }
    resample_polyline(&center, 2.8, false)
}

fn build_satin_edge_run(
    synced: &SyncedRails,
    avg_width: f64,
    total_len: f64,
    close_loop: bool,
) -> Vec<Point> {
    if avg_width < 1.8 {
        return build_satin_center_run(synced, total_len);
    }
    let inset_mm = 0.65_f64.min(avg_width * 0.28);
    let margin = if synced.is_closed {
        0.0
    } else {
        (0.5 / total_len).min(0.12)
    };
    let samples = ((total_len / 1.5).ceil() as usize).clamp(6, 240);
    let mut left_edge = Vec::with_capacity(samples + 1);
    let mut right_edge = Vec::with_capacity(samples + 1);

    for i in 0..=samples {
        let u = margin + (1.0 - 2.0 * margin) * (i as f64 / samples as f64);
        let (l, r) = synced.sample_pair_at_fraction(u);
        let w = l.dist(r);
        let f = if w > 1e-4 {
            (inset_mm / w).min(0.40)
        } else {
            0.5
        };
        left_edge.push(l.lerp(r, f));
        right_edge.push(r.lerp(l, f));
    }

    let left_res = resample_polyline(&left_edge, 2.6, false);
    let mut right_res = resample_polyline(&right_edge, 2.6, false);
    right_res.reverse();

    let mut combined = left_res;
    combined.extend(right_res);
    if close_loop && let Some(&first) = combined.first() {
        combined.push(first);
    }
    combined
}

fn build_satin_zigzag(
    synced: &SyncedRails,
    avg_width: f64,
    total_len: f64,
    params: &StitchParams,
    double: bool,
) -> Vec<Point> {
    let pitch = (params.density_mm * 3.0).clamp(1.0, 3.2);
    let steps = ((total_len / pitch).ceil() as usize).max(2);
    let inset_mm = 0.35_f64.min(avg_width * 0.22);
    let margin = if synced.is_closed {
        0.0
    } else {
        (0.45 / total_len).min(0.10)
    };

    let sample_inset = |u: f64, on_left: bool| -> Point {
        let (l, r) = synced.sample_pair_at_fraction(u);
        let w = l.dist(r);
        let f = if w > 1e-4 {
            (inset_mm / w).min(0.38)
        } else {
            0.5
        };
        if on_left { l.lerp(r, f) } else { r.lerp(l, f) }
    };

    let mut pts = Vec::with_capacity(steps * if double { 2 } else { 1 } + 4);
    for i in 0..=steps {
        let u = margin + (1.0 - 2.0 * margin) * (i as f64 / steps as f64);
        pts.push(sample_inset(u, i.is_multiple_of(2)));
    }

    if double {
        // Opposing return pass shifted in parity creates criss-cross stabilization diamonds
        // (essential on stretchy knits like Black Pique!).
        for i in (0..=steps).rev() {
            let u = margin + (1.0 - 2.0 * margin) * (i as f64 / steps as f64);
            pts.push(sample_inset(u, !i.is_multiple_of(2)));
        }
    }
    pts
}

fn build_satin_tatami_underlay(
    synced: &SyncedRails,
    avg_width: f64,
    total_len: f64,
    params: &StitchParams,
) -> Vec<Point> {
    // Sparse wide cross-lattice with center tacking stitches for wide satin bars.
    let pitch = (params.density_mm * 3.5).clamp(1.2, 3.6);
    let steps = ((total_len / pitch).ceil() as usize).max(2);
    let inset_mm = 0.40_f64.min(avg_width * 0.22);
    let mut pts = Vec::with_capacity(steps * 2 + 2);
    for i in 0..=steps {
        let u = i as f64 / steps as f64;
        let (l, r) = synced.sample_pair_at_fraction(u);
        let w = l.dist(r);
        let f = if w > 1e-4 {
            (inset_mm / w).min(0.35)
        } else {
            0.5
        };
        let a = l.lerp(r, f);
        let b = r.lerp(l, f);
        let mid = a.lerp(b, 0.5);
        if i.is_multiple_of(2) {
            pts.push(a);
            if w > 5.0 {
                pts.push(mid);
            }
            pts.push(b);
        } else {
            pts.push(b);
            if w > 5.0 {
                pts.push(mid);
            }
            pts.push(a);
        }
    }
    pts
}

/// Compile all configured underlay passes for a filled polygon with holes.
///
/// Every emitted underlay stitch is strictly inside `poly.outer` and outside all `poly.holes`.
pub fn compile_fill_underlay(poly: &PolyWithHoles, params: &StitchParams) -> Vec<StitchRun> {
    if params.underlay.is_empty() || poly.area() < 1.0 {
        return Vec::new();
    }

    let mut runs: Vec<StitchRun> = Vec::new();
    let min_l = params.min_stitch_mm.clamp(0.25, 1.5);
    let max_l = params.max_stitch_mm.clamp(3.0, 12.0);

    for &kind in &params.underlay {
        let mut kind_runs = match kind {
            UnderlayKind::None => Vec::new(),
            UnderlayKind::EdgeRun => build_fill_edge_run(poly, 0.70, 2.8),
            UnderlayKind::Contour => build_fill_contour_underlay(poly, params),
            UnderlayKind::CenterRun => build_fill_center_run(poly, params),
            UnderlayKind::Tatami => build_fill_sparse_scanline(
                poly,
                params.angle_deg + 90.0,
                (params.density_mm * 3.5).clamp(1.2, 3.6),
                params.stitch_length_mm.clamp(3.5, 6.0),
                0.55,
            ),
            UnderlayKind::ZigZag => build_fill_sparse_scanline(
                poly,
                params.angle_deg + 90.0,
                (params.density_mm * 3.0).clamp(1.1, 3.2),
                params.stitch_length_mm.clamp(4.0, 7.5),
                0.55,
            ),
            UnderlayKind::DoubleZigZag => {
                let spacing = (params.density_mm * 3.5).clamp(1.3, 3.6);
                let step = params.stitch_length_mm.clamp(3.8, 6.5);
                let mut r1 =
                    build_fill_sparse_scanline(poly, params.angle_deg + 45.0, spacing, step, 0.55);
                let r2 =
                    build_fill_sparse_scanline(poly, params.angle_deg - 45.0, spacing, step, 0.55);
                r1.extend(r2);
                r1
            }
        };

        for mut r in kind_runs.drain(..) {
            r.points = clamp_stitch_lengths(&r.points, min_l, max_l);
            // Hard safety filter: guarantee zero underlay points inside any hole.
            if r.points.len() >= 2 && r.points.iter().all(|&p| !poly.in_any_hole(p)) {
                r.is_underlay = true;
                r.lock_start = runs.is_empty() && params.lock_stitches;
                r.lock_end = false;
                runs.push(r);
            }
        }
    }

    runs
}

fn build_fill_edge_run(poly: &PolyWithHoles, inset_mm: f64, step_mm: f64) -> Vec<StitchRun> {
    let mut runs = Vec::new();
    let rings = inset_polygon(poly, inset_mm);
    for ring in rings {
        let pts = resample_closed_ring(&ring, step_mm);
        if pts.len() >= 3 {
            runs.push(StitchRun {
                points: pts,
                is_underlay: true,
                lock_start: false,
                lock_end: false,
            });
        }
    }

    // Also stabilize edges around interior holes with an outset collar if room permits.
    for h in &poly.holes {
        let mut h_ccw = h.clone();
        ensure_ccw(&mut h_ccw);
        if let Some(collar) = offset_ring_miter(&h_ccw, inset_mm) {
            let pts = resample_closed_ring(&collar, step_mm);
            if pts.len() >= 3 && pts.iter().all(|&p| poly.contains(p)) {
                runs.push(StitchRun {
                    points: pts,
                    is_underlay: true,
                    lock_start: false,
                    lock_end: false,
                });
            }
        }
    }
    runs
}

fn build_fill_contour_underlay(poly: &PolyWithHoles, params: &StitchParams) -> Vec<StitchRun> {
    let d1 = 0.70;
    let d2 = d1 + (params.density_mm * 3.5).clamp(1.4, 3.0);
    let levels = extract_sdf_contours(poly, &[d1, d2]);
    let mut runs = Vec::new();
    for rings in levels {
        for ring in rings {
            let pts = resample_closed_ring(&ring, 2.8);
            if pts.len() >= 3 {
                runs.push(StitchRun {
                    points: pts,
                    is_underlay: true,
                    lock_start: false,
                    lock_end: false,
                });
            }
        }
    }
    runs
}

fn build_fill_center_run(poly: &PolyWithHoles, params: &StitchParams) -> Vec<StitchRun> {
    let angle = params.angle_deg.to_radians();
    let rot = poly.rotated(-angle);
    let mid_y = rot.bounds.center().y;
    let spans = scanline_intervals(&rot, mid_y, 0.0, 0.55);
    let mut runs = Vec::new();
    for (x0, x1) in spans {
        let inset_x0 = x0 + 0.6;
        let inset_x1 = x1 - 0.6;
        if inset_x1 - inset_x0 < 1.0 {
            continue;
        }
        let a = Point::new(inset_x0, mid_y).rotate(angle);
        let b = Point::new(inset_x1, mid_y).rotate(angle);
        let pts = resample_uniform(&[a, b], 2.8);
        if pts.len() >= 2 && pts.iter().all(|&p| !poly.in_any_hole(p)) {
            runs.push(StitchRun {
                points: pts,
                is_underlay: true,
                lock_start: false,
                lock_end: false,
            });
        }
    }
    runs
}

fn build_fill_sparse_scanline(
    poly: &PolyWithHoles,
    angle_deg: f64,
    row_spacing_mm: f64,
    stitch_len_mm: f64,
    edge_inset_mm: f64,
) -> Vec<StitchRun> {
    let angle = angle_deg.to_radians();
    let rot = poly.rotated(-angle);
    let b = rot.bounds;
    if b.is_empty() || b.height() < edge_inset_mm * 2.0 {
        return Vec::new();
    }

    // Collect clipped scanlines with inset margins from outer boundary and holes.
    let mut rows: Vec<(f64, Vec<(f64, f64)>)> = Vec::new();
    let mut y = b.min_y + edge_inset_mm.max(row_spacing_mm * 0.5);
    let y_max = b.max_y - edge_inset_mm;
    while y <= y_max + 1e-6 {
        let raw = scanline_intervals(&rot, y, 0.0, edge_inset_mm);
        let inset_spans: Vec<(f64, f64)> = raw
            .into_iter()
            .filter_map(|(a, c)| {
                let na = a + edge_inset_mm;
                let nc = c - edge_inset_mm;
                if nc - na >= 0.8 { Some((na, nc)) } else { None }
            })
            .collect();
        if !inset_spans.is_empty() {
            rows.push((y, inset_spans));
        }
        y += row_spacing_mm;
    }

    if rows.is_empty() {
        return Vec::new();
    }

    // Group into connected monotonic sub-regions so underlay never jumps across holes.
    let mut regions: Vec<Vec<(f64, f64, f64)>> = Vec::new();
    let mut active: Vec<(usize, f64, f64)> = Vec::new(); // (region_idx, x0, x1)

    for (ry, spans) in rows {
        let mut next_active: Vec<(usize, f64, f64)> = Vec::new();
        let mut parent_hits = vec![0usize; active.len()];
        let mut span_parents: Vec<Vec<usize>> = vec![Vec::new(); spans.len()];

        for (si, &(sx0, sx1)) in spans.iter().enumerate() {
            for (ai, &(_, ax0, ax1)) in active.iter().enumerate() {
                if sx0 < ax1 && ax0 < sx1 {
                    parent_hits[ai] += 1;
                    span_parents[si].push(ai);
                }
            }
        }

        for (si, &(sx0, sx1)) in spans.iter().enumerate() {
            if span_parents[si].len() == 1 && parent_hits[span_parents[si][0]] == 1 {
                let reg_idx = active[span_parents[si][0]].0;
                regions[reg_idx].push((ry, sx0, sx1));
                next_active.push((reg_idx, sx0, sx1));
            } else {
                let reg_idx = regions.len();
                regions.push(vec![(ry, sx0, sx1)]);
                next_active.push((reg_idx, sx0, sx1));
            }
        }
        active = next_active;
    }

    let mut runs: Vec<StitchRun> = Vec::new();
    let mut current_pts: Vec<Point> = Vec::new();

    for reg in regions {
        let mut reg_pts: Vec<Point> = Vec::new();
        for (idx, &(ry, x0, x1)) in reg.iter().enumerate() {
            let p_left = Point::new(x0, ry).rotate(angle);
            let p_right = Point::new(x1, ry).rotate(angle);
            let (start, end) = if idx.is_multiple_of(2) {
                (p_left, p_right)
            } else {
                (p_right, p_left)
            };
            let line = resample_uniform(&[start, end], stitch_len_mm);
            reg_pts.extend(line);
        }
        if reg_pts.len() < 2 {
            continue;
        }
        if let Some(&last_pt) = current_pts.last() {
            let next_start = reg_pts[0];
            if let Some(travel) = route_interior_path(last_pt, next_start, poly, 3.0) {
                current_pts.extend(travel.into_iter().skip(1));
                current_pts.extend(reg_pts.into_iter().skip(1));
            } else {
                runs.push(StitchRun {
                    points: std::mem::take(&mut current_pts),
                    is_underlay: true,
                    lock_start: false,
                    lock_end: false,
                });
                current_pts = reg_pts;
            }
        } else {
            current_pts = reg_pts;
        }
    }

    if current_pts.len() >= 2 {
        runs.push(StitchRun {
            points: current_pts,
            is_underlay: true,
            lock_start: false,
            lock_end: false,
        });
    }
    runs
}

/// Emit a genuine 3-step micro tie-in lock sequence (~0.42 mm steps) along `start -> next`.
///
/// Staying strictly along the verified interior segment `start -> next` guarantees the lock
/// stitches never poke outside boundaries or enter interior holes, while keeping every step
/// (including the step from the final lock drop to `next`) safely above the 0.35 mm tiny-stitch
/// diagnostic threshold.
pub fn emit_tie_in(
    start: Point,
    next: Point,
    object_index: Option<usize>,
    is_underlay: bool,
    out: &mut Vec<CompiledStitch>,
) {
    let delta = next.sub(start);
    let len = delta.len();
    if len < 0.45 {
        out.push(CompiledStitch::normal(
            start.x,
            start.y,
            object_index,
            is_underlay,
        ));
        return;
    }
    let dir = delta.scale(1.0 / len);
    // 3-step forward-back-forward lock: p0 -> p1 (+0.42mm) -> p2 (+0.02mm) -> caller emits `next`.
    let step = 0.44_f64.min(len * 0.85);
    let back_offset = (step * 0.05).min(0.03);
    let p0 = start;
    let p1 = start.add(dir.scale(step));
    let p2 = start.add(dir.scale(back_offset));

    for p in [p0, p1, p2] {
        out.push(CompiledStitch::normal(p.x, p.y, object_index, is_underlay));
    }
}

/// Emit a genuine 3-step micro tie-off lock sequence (~0.42 mm steps) tucked backward along
/// `end -> prev` before a trim, jump, or color change.
pub fn emit_tie_off(
    prev: Point,
    end: Point,
    object_index: Option<usize>,
    is_underlay: bool,
    out: &mut Vec<CompiledStitch>,
) {
    let back = prev.sub(end);
    let len = back.len();
    if len < 0.45 {
        return;
    }
    let dir = back.scale(1.0 / len);
    let step = 0.44_f64.min(len * 0.85);
    let back_offset = (step * 0.05).min(0.03);
    let p1 = end.add(dir.scale(step));
    let p2 = end.add(dir.scale(back_offset));
    let p3 = end.add(dir.scale((step * 1.02).min(len * 0.90)));

    for p in [p1, p2, p3] {
        out.push(CompiledStitch::normal(p.x, p.y, object_index, is_underlay));
    }
}
