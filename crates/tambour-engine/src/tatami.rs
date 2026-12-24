//! Tatami and specialty fill compiler covering all 7 `FillPattern` variants.
//!
//! Patterns:
//! - `TatamiStandard`: rotated scanlines, exact hole subtraction, brick stagger, island
//!   decomposition, and shortest interior travel routing around holes
//! - `TatamiBrick`: crisp architectural running-bond paired-course brick fill
//! - `Wave`: sinusoidal phase-modulated scanlines clipped to outer + holes
//! - `Contour`: concentric SDF iso-contour rings stepping inward by `density_mm`
//! - `Ripple`: radiating concentric water-ripple rings from centroid clipped to boundary
//! - `CrossStitch`: authentic 2-pass Danish diagonal X-stitch grid clipped to outer + holes
//! - `Stipple`: continuous meandering space-filling quilting curve via spanning-tree dual cycle

use std::collections::{HashMap, HashSet, VecDeque};
use std::f64::consts::TAU;
use tambour_model::{BezierPath, FillPattern, Point, StitchParams};

use crate::StitchRun;
use crate::poly::{
    PolyWithHoles, chaikin_smooth, clamp_stitch_lengths, clip_polyline_to_polygon,
    extract_sdf_contours, offset_ring_miter, paths_to_polygons, resample_closed_ring,
    resample_polyline, ring_self_intersects, route_interior_path, scanline_intervals,
    segment_crosses_hole, segment_inside_polygon,
};
use crate::underlay;

/// Safety buffer around interior holes (mm) so flattened Bézier sagitta and rotation
/// rounding never allow a stitch to intrude inside a curved hole.
const HOLE_MARGIN_MM: f64 = 0.08;

/// Compile a filled polygon (`outer` + `holes`) using the selected `FillPattern`,
/// preceded by all configured underlay passes.
pub fn compile_fill(
    outer: &BezierPath,
    holes: &[BezierPath],
    pattern: FillPattern,
    params: &StitchParams,
) -> Vec<StitchRun> {
    let polys = paths_to_polygons(outer, holes, 0.05);
    if polys.is_empty() {
        return Vec::new();
    }

    let mut all_runs = Vec::new();
    for poly in &polys {
        let mut u_runs = underlay::compile_fill_underlay(poly, params);
        all_runs.append(&mut u_runs);

        let mut top_runs = match pattern {
            FillPattern::TatamiStandard => compile_tatami_scanline(poly, params, false),
            FillPattern::TatamiBrick => compile_tatami_scanline(poly, params, true),
            FillPattern::Wave => compile_wave_fill(poly, params),
            FillPattern::Contour => compile_contour_fill(poly, params),
            FillPattern::Ripple => compile_ripple_fill(poly, params),
            FillPattern::CrossStitch => compile_cross_stitch_fill(poly, params),
            FillPattern::Stipple => compile_stipple_fill(poly, params),
        };
        all_runs.append(&mut top_runs);
    }
    all_runs
}

/// A single horizontal scanline span in rotated local space.
#[derive(Debug, Clone, Copy)]
struct ScanSpan {
    row_idx: usize,
    y: f64,
    x0: f64,
    x1: f64,
}

/// Compile `TatamiStandard` or `TatamiBrick` with exact hole subtraction, connected
/// monotonic region decomposition, and interior travel routing around holes.
fn compile_tatami_scanline(
    poly: &PolyWithHoles,
    params: &StitchParams,
    brick_mode: bool,
) -> Vec<StitchRun> {
    let density = params.density_mm.clamp(0.20, 4.0);
    let min_stitch = params.min_stitch_mm.clamp(0.20, 3.0);
    let max_stitch = params.max_stitch_mm.clamp(min_stitch + 0.5, 12.1);
    let stitch_len = params
        .stitch_length_mm
        .clamp(min_stitch.max(1.0), max_stitch);
    let pull_comp = params.pull_comp_mm.clamp(0.0, 2.0);
    let stagger = if brick_mode {
        0.50
    } else {
        params.stagger_offset.clamp(0.05, 0.95)
    };
    let angle = params.angle_deg.to_radians();

    let rot = poly.rotated(-angle);
    let b = rot.bounds;
    if b.is_empty() {
        return Vec::new();
    }

    // 1. Scanline intersection with outer pull-comp expansion and exact hole subtraction.
    let mut rows: Vec<Vec<ScanSpan>> = Vec::new();
    let mut y = b.min_y + 0.5 * density;
    let mut row_idx = 0usize;
    while y <= b.max_y - 1e-4 {
        let spans = scanline_intervals(&rot, y, pull_comp, HOLE_MARGIN_MM);
        let filtered: Vec<ScanSpan> = spans
            .into_iter()
            .filter(|&(x0, x1)| x1 - x0 >= min_stitch.max(0.25))
            .map(|(x0, x1)| ScanSpan { row_idx, y, x0, x1 })
            .collect();
        if !filtered.is_empty() {
            rows.push(filtered);
        }
        y += density;
        row_idx += 1;
    }

    if rows.is_empty() {
        return Vec::new();
    }

    // 2. Decompose into connected monotonic regions (splits cleanly whenever a hole divides a span).
    let regions = decompose_scan_regions(&rows);
    if regions.is_empty() {
        return Vec::new();
    }

    // 3. Build world-space stitch sequences for each region, ordered greedily by nearest endpoint.
    let mut built_regions: Vec<Vec<Point>> = Vec::with_capacity(regions.len());
    for reg in regions {
        let pts = stitch_tatami_region(
            &reg, angle, stitch_len, min_stitch, max_stitch, stagger, brick_mode, poly,
        );
        if pts.len() >= 2 {
            built_regions.push(pts);
        }
    }

    connect_regions_with_interior_travel(built_regions, poly, params, min_stitch, max_stitch)
}

fn decompose_scan_regions(rows: &[Vec<ScanSpan>]) -> Vec<Vec<ScanSpan>> {
    let mut regions: Vec<Vec<ScanSpan>> = Vec::new();
    let mut active: Vec<(usize, ScanSpan)> = Vec::new();

    for row in rows {
        let mut parent_hits = vec![0usize; active.len()];
        let mut span_parents: Vec<Vec<usize>> = vec![Vec::new(); row.len()];

        for (si, sp) in row.iter().enumerate() {
            for (ai, &(_, act)) in active.iter().enumerate() {
                // Must be adjacent row index (no empty gap row) and overlap horizontally.
                if sp.row_idx <= act.row_idx + 1 && sp.x0 < act.x1 && act.x0 < sp.x1 {
                    parent_hits[ai] += 1;
                    span_parents[si].push(ai);
                }
            }
        }

        let mut next_active = Vec::with_capacity(row.len());
        for (si, &sp) in row.iter().enumerate() {
            if span_parents[si].len() == 1 && parent_hits[span_parents[si][0]] == 1 {
                let reg_idx = active[span_parents[si][0]].0;
                regions[reg_idx].push(sp);
                next_active.push((reg_idx, sp));
            } else {
                let reg_idx = regions.len();
                regions.push(vec![sp]);
                next_active.push((reg_idx, sp));
            }
        }
        active = next_active;
    }

    regions
}

#[allow(clippy::too_many_arguments)]
fn stitch_tatami_region(
    reg: &[ScanSpan],
    angle: f64,
    stitch_len: f64,
    min_stitch: f64,
    max_stitch: f64,
    stagger: f64,
    brick_mode: bool,
    poly: &PolyWithHoles,
) -> Vec<Point> {
    let mut pts: Vec<Point> = Vec::with_capacity(reg.len() * 6);
    for (local_row, sp) in reg.iter().enumerate() {
        let left_to_right = local_row.is_multiple_of(2);
        let phase = if brick_mode {
            // Paired courses: 2 rows per architectural brick course, shifted by 0.5 running bond.
            let course = sp.row_idx / 2;
            if course.is_multiple_of(2) { 0.0 } else { 0.5 }
        } else {
            // Smooth staggered tatami needle-drop cadence with subtle cycle shift to eliminate ridges.
            let cycle = sp.row_idx / 4;
            let raw = (sp.row_idx as f64) * stagger + (cycle as f64) * 0.13;
            raw - raw.floor()
        };

        let mut xs = staggered_span_xs(sp.x0, sp.x1, stitch_len, min_stitch, max_stitch, phase);
        if !left_to_right {
            xs.reverse();
        }
        let row_world: Vec<Point> = xs
            .into_iter()
            .map(|x| Point::new(x, sp.y).rotate(angle))
            .filter(|&p| !poly.in_any_hole(p))
            .collect();

        if row_world.len() < 2 {
            continue;
        }

        // Guard row-to-row step against crossing any hole on sharp concave corners.
        if let Some(&prev) = pts.last() {
            let next_start = row_world[0];
            if crosses_any_hole(prev, next_start, poly)
                && let Some(detour) = route_interior_path(prev, next_start, poly, stitch_len)
            {
                pts.extend(detour.into_iter().skip(1));
                pts.extend(row_world.into_iter().skip(1));
                continue;
            }
        }
        pts.extend(row_world);
    }
    clamp_stitch_lengths(&pts, min_stitch, max_stitch)
}

/// Place staggered needle penetrations along `[x0, x1]`.
fn staggered_span_xs(
    x0: f64,
    x1: f64,
    stitch_len: f64,
    min_stitch: f64,
    max_stitch: f64,
    phase: f64,
) -> Vec<f64> {
    let width = x1 - x0;
    if width <= stitch_len {
        return vec![x0, x1];
    }

    let mut xs = Vec::with_capacity((width / stitch_len).ceil() as usize + 2);
    xs.push(x0);

    // Align global phase grid so adjacent rows interlock uniformly across the whole fill.
    let origin = phase * stitch_len;
    let first_k = ((x0 - origin) / stitch_len).floor() as i64 + 1;
    let mut x = origin + first_k as f64 * stitch_len;
    let edge_guard = min_stitch.max(0.35);

    while x < x1 - edge_guard {
        if x - *xs.last().unwrap() >= edge_guard {
            xs.push(x);
        }
        x += stitch_len;
    }

    // Ensure final span never exceeds max_stitch (if a large gap remained near x1).
    let last = *xs.last().unwrap();
    if x1 - last > max_stitch {
        let extra = ((x1 - last) / stitch_len).ceil() as usize;
        for k in 1..extra {
            xs.push(last + (x1 - last) * (k as f64 / extra as f64));
        }
    }
    xs.push(x1);
    xs
}

/// Compile `FillPattern::Wave` — sinusoidal phase-modulated scanlines clipped cleanly to outer + holes.
fn compile_wave_fill(poly: &PolyWithHoles, params: &StitchParams) -> Vec<StitchRun> {
    let density = params.density_mm.clamp(0.20, 4.0);
    let min_stitch = params.min_stitch_mm.clamp(0.20, 3.0);
    let max_stitch = params.max_stitch_mm.clamp(min_stitch + 0.5, 12.1);
    let stitch_len = params
        .stitch_length_mm
        .clamp(min_stitch.max(1.0), max_stitch);
    let pull_comp = params.pull_comp_mm.clamp(0.0, 2.0);
    let amp = params.wave_amplitude_mm.clamp(0.4, 14.0);
    let period = params.wave_period_mm.clamp(2.5, 100.0);
    let angle = params.angle_deg.to_radians();

    let rot_orig = poly.rotated(-angle);
    if rot_orig.bounds.is_empty() {
        return Vec::new();
    }

    // Apply pull compensation outward on outer boundary ONLY, never shrinking holes.
    let clip_poly = expand_outer_only(&rot_orig, pull_comp);
    let b = clip_poly.bounds;

    #[derive(Clone)]
    struct WaveSpan {
        row_idx: usize,
        x_min: f64,
        x_max: f64,
        pts: Vec<Point>,
    }

    let dx = (period / 22.0).clamp(0.45, 1.4);
    let mut rows: Vec<Vec<WaveSpan>> = Vec::new();
    let mut y_base = b.min_y - amp + 0.5 * density;
    let y_end = b.max_y + amp;
    let mut row_idx = 0usize;

    while y_base <= y_end + 1e-4 {
        // Sample one complete sinusoidal wave across the polygon's X span.
        let mut wave_line = Vec::new();
        let mut x = b.min_x - 0.25;
        let x_end = b.max_x + 0.25;
        while x < x_end {
            let y = y_base + amp * (TAU * x / period).sin();
            wave_line.push(Point::new(x, y));
            x += dx;
        }
        wave_line.push(Point::new(
            x_end,
            y_base + amp * (TAU * x_end / period).sin(),
        ));

        let clipped = clip_polyline_to_polygon(&wave_line, &clip_poly, HOLE_MARGIN_MM);
        let mut row_spans = Vec::new();
        for piece in clipped {
            let len: f64 = piece.windows(2).map(|w| w[0].dist(w[1])).sum();
            if len < min_stitch.max(0.3) {
                continue;
            }
            let x_min = piece.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
            let x_max = piece.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
            row_spans.push(WaveSpan {
                row_idx,
                x_min,
                x_max,
                pts: piece,
            });
        }
        if !row_spans.is_empty() {
            rows.push(row_spans);
        }
        y_base += density;
        row_idx += 1;
    }

    if rows.is_empty() {
        return Vec::new();
    }

    // Group wave spans into connected monotonic regions around holes.
    let mut regions: Vec<Vec<WaveSpan>> = Vec::new();
    let mut active: Vec<(usize, usize, f64, f64)> = Vec::new(); // (reg_idx, row_idx, x_min, x_max)

    for row in rows {
        let mut parent_hits = vec![0usize; active.len()];
        let mut span_parents: Vec<Vec<usize>> = vec![Vec::new(); row.len()];

        for (si, sp) in row.iter().enumerate() {
            for (ai, &(_, act_row, ax0, ax1)) in active.iter().enumerate() {
                if sp.row_idx <= act_row + 1 && sp.x_min < ax1 && ax0 < sp.x_max {
                    parent_hits[ai] += 1;
                    span_parents[si].push(ai);
                }
            }
        }

        let mut next_active = Vec::with_capacity(row.len());
        for (si, sp) in row.into_iter().enumerate() {
            let x_min = sp.x_min;
            let x_max = sp.x_max;
            let r_i = sp.row_idx;
            if span_parents[si].len() == 1 && parent_hits[span_parents[si][0]] == 1 {
                let reg_idx = active[span_parents[si][0]].0;
                regions[reg_idx].push(sp);
                next_active.push((reg_idx, r_i, x_min, x_max));
            } else {
                let reg_idx = regions.len();
                regions.push(vec![sp]);
                next_active.push((reg_idx, r_i, x_min, x_max));
            }
        }
        active = next_active;
    }

    // Resample each wave curve smoothly (keeping shorter steps when wave curvature is tight)
    // and stitch each region alternating direction.
    let curve_step = stitch_len.min((period * 0.22).max(1.2));
    let mut built_regions = Vec::with_capacity(regions.len());

    for reg in regions {
        let mut pts: Vec<Point> = Vec::new();
        for (local_idx, sp) in reg.into_iter().enumerate() {
            let mut res = resample_polyline(&sp.pts, curve_step, false);
            if !local_idx.is_multiple_of(2) {
                res.reverse();
            }
            let world: Vec<Point> = res
                .into_iter()
                .map(|p| p.rotate(angle))
                .filter(|&p| !poly.in_any_hole(p))
                .collect();
            if world.len() < 2 {
                continue;
            }
            if let Some(&prev) = pts.last() {
                let next_start = world[0];
                if crosses_any_hole(prev, next_start, poly)
                    && let Some(detour) = route_interior_path(prev, next_start, poly, stitch_len)
                {
                    pts.extend(detour.into_iter().skip(1));
                    pts.extend(world.into_iter().skip(1));
                    continue;
                }
            }
            pts.extend(world);
        }
        let clamped = clamp_stitch_lengths(&pts, min_stitch, max_stitch);
        if clamped.len() >= 2 {
            built_regions.push(clamped);
        }
    }

    connect_regions_with_interior_travel(built_regions, poly, params, min_stitch, max_stitch)
}

/// Compile `FillPattern::Contour` — concentric inset rings stepping inward by `density_mm`.
fn compile_contour_fill(poly: &PolyWithHoles, params: &StitchParams) -> Vec<StitchRun> {
    let density = params.density_mm.clamp(0.20, 4.0);
    let min_stitch = params.min_stitch_mm.clamp(0.20, 3.0);
    let max_stitch = params.max_stitch_mm.clamp(min_stitch + 0.5, 12.1);
    let stitch_len = params
        .stitch_length_mm
        .clamp(min_stitch.max(1.0), max_stitch);
    let pull_comp = params.pull_comp_mm.clamp(0.0, 2.0);

    let expanded = expand_outer_only(poly, pull_comp);
    let max_r = 0.55 * expanded.bounds.width().min(expanded.bounds.height());
    if max_r < 0.2 {
        return Vec::new();
    }

    let mut distances = Vec::new();
    let mut d = (0.4 * density).max(0.12);
    while d <= max_r && distances.len() < 160 {
        distances.push(d);
        d += density;
    }
    if distances.is_empty() {
        return Vec::new();
    }

    // Extract all concentric levels in a single SDF pass.
    let levels = extract_sdf_contours(&expanded, &distances);

    // Flatten rings into closed polylines (keeping only hole-safe points).
    let mut closed_rings: Vec<Vec<Point>> = Vec::new();
    let ring_step = stitch_len.min(2.6);
    for rings in levels {
        for ring in rings {
            let res = resample_closed_ring(&ring, ring_step);
            if res.len() >= 4
                && res.iter().all(|&p| !poly.in_any_hole(p))
                && res.windows(2).all(|w| !crosses_any_hole(w[0], w[1], poly))
            {
                closed_rings.push(res);
            }
        }
    }

    if closed_rings.is_empty() {
        return Vec::new();
    }

    // Spiral-chain concentric rings by rotating each ring's seam vertex to the nearest point
    // from the previous ring's end, avoiding jumps wherever rings are nested.
    let mut ordered: Vec<Vec<Point>> = Vec::with_capacity(closed_rings.len());
    let mut used = vec![false; closed_rings.len()];

    used[0] = true;
    ordered.push(closed_rings[0].clone());

    for _ in 1..closed_rings.len() {
        let cur_end = *ordered.last().unwrap().last().unwrap();
        let mut best_ring = usize::MAX;
        let mut best_vtx = 0usize;
        let mut best_dist = f64::INFINITY;

        for (ri, ring) in closed_rings.iter().enumerate() {
            if used[ri] {
                continue;
            }
            let unique_n = ring.len().saturating_sub(1);
            for (vi, &p) in ring.iter().enumerate().take(unique_n) {
                let d = cur_end.dist_sq(p);
                if d < best_dist {
                    best_dist = d;
                    best_ring = ri;
                    best_vtx = vi;
                }
            }
        }

        if best_ring == usize::MAX {
            break;
        }
        used[best_ring] = true;
        let rotated = rotate_closed_polyline(&closed_rings[best_ring], best_vtx);
        ordered.push(rotated);
    }

    connect_regions_with_interior_travel(ordered, poly, params, min_stitch, max_stitch)
}

/// Compile `FillPattern::Ripple` — radiating concentric water-ripple rings from shape centroid
/// clipped cleanly against outer boundary and holes.
fn compile_ripple_fill(poly: &PolyWithHoles, params: &StitchParams) -> Vec<StitchRun> {
    let density = params.density_mm.clamp(0.20, 4.0);
    let min_stitch = params.min_stitch_mm.clamp(0.20, 3.0);
    let max_stitch = params.max_stitch_mm.clamp(min_stitch + 0.5, 12.1);
    let stitch_len = params
        .stitch_length_mm
        .clamp(min_stitch.max(1.0), max_stitch);
    let pull_comp = params.pull_comp_mm.clamp(0.0, 2.0);

    let clip_poly = expand_outer_only(poly, pull_comp);
    let center = poly.outer_centroid();
    let max_r = clip_poly
        .outer
        .iter()
        .map(|&p| center.dist(p))
        .fold(0.0_f64, f64::max)
        + density;

    if max_r < density {
        return Vec::new();
    }

    // Subtle organic water ripple amplitude (bounded strictly < 0.30 * density so rings never cross).
    let ripple_amp = (params.wave_amplitude_mm * 0.12)
        .min(density * 0.28)
        .min(0.35);
    let mut pieces: Vec<Vec<Point>> = Vec::new();

    let mut r = density;
    let mut ring_idx = 0usize;
    while r <= max_r && ring_idx < 260 {
        let circ = TAU * r;
        let target_chord = stitch_len.min(2.4).max(min_stitch * 1.4);
        let segs = ((circ / target_chord).ceil() as usize).clamp(12, 240);

        let mut circle_pts = Vec::with_capacity(segs + 1);
        for k in 0..=segs {
            let theta = TAU * (k as f64 / segs as f64);
            let r_eff = r + ripple_amp * (theta * 5.0 + r * 0.25).sin();
            circle_pts.push(Point::new(
                center.x + r_eff * theta.cos(),
                center.y + r_eff * theta.sin(),
            ));
        }

        // Fast check: if the entire ring fits inside outer and outside all holes with safety margin, keep intact.
        let fully_inside = circle_pts
            .iter()
            .all(|&p| clip_poly.contains(p) && clip_poly.dist_to_holes(p) >= HOLE_MARGIN_MM)
            && circle_pts
                .windows(2)
                .all(|w| segment_inside_polygon(w[0], w[1], &clip_poly));

        if fully_inside {
            if circle_pts.iter().all(|&p| !poly.in_any_hole(p)) {
                pieces.push(circle_pts);
            }
        } else {
            let clipped = clip_polyline_to_polygon(&circle_pts, &clip_poly, HOLE_MARGIN_MM);
            for arc in clipped {
                let res = resample_polyline(&arc, target_chord, false);
                let safe: Vec<Point> = res
                    .into_iter()
                    .filter(|&p| {
                        !poly.in_any_hole(p) && poly.dist_to_holes(p) >= HOLE_MARGIN_MM * 0.4
                    })
                    .collect();
                if safe.len() >= 2
                    && safe[0].dist(*safe.last().unwrap()) >= min_stitch * 0.5
                    && safe.windows(2).all(|w| !crosses_any_hole(w[0], w[1], poly))
                {
                    pieces.push(safe);
                }
            }
        }

        r += density;
        ring_idx += 1;
    }

    if pieces.is_empty() {
        return Vec::new();
    }

    // Order ripple arcs/rings outward with seam rotation on closed rings and greedy nearest-end.
    let ordered = order_pieces_greedy(pieces);
    connect_regions_with_interior_travel(ordered, poly, params, min_stitch, max_stitch)
}

/// Compile `FillPattern::CrossStitch` — true diagonal X-stitch grid (2 passes per cell)
/// clipped strictly to outer + holes.
fn compile_cross_stitch_fill(poly: &PolyWithHoles, params: &StitchParams) -> Vec<StitchRun> {
    let min_stitch = params.min_stitch_mm.clamp(0.20, 3.0);
    let max_stitch = params.max_stitch_mm.clamp(min_stitch + 0.5, 12.1);
    let angle = params.angle_deg.to_radians();
    let rot = poly.rotated(-angle);
    let b = rot.bounds;
    if b.is_empty() {
        return Vec::new();
    }

    // Classic Aida-cloth cell pitch scaled cleanly from density_mm (0.42 mm -> ~2.3 mm X-cells).
    let base_cell = (params.density_mm * 5.5).clamp(1.4, (max_stitch * 0.65).min(5.0));

    let mut active_cells = collect_cross_cells(&rot, base_cell);
    let mut cell = base_cell;
    if active_cells.is_empty() && base_cell > 1.0 {
        cell = (base_cell * 0.55).max(0.85);
        active_cells = collect_cross_cells(&rot, cell);
    }
    if active_cells.is_empty() {
        return Vec::new();
    }

    let origin_x = b.min_x;
    let origin_y = b.min_y;

    // Group active cells by row `gy` and split each row into contiguous horizontal runs.
    let mut by_row: HashMap<i32, Vec<i32>> = HashMap::new();
    for (gx, gy) in active_cells {
        by_row.entry(gy).or_default().push(gx);
    }
    let mut row_keys: Vec<i32> = by_row.keys().copied().collect();
    row_keys.sort_unstable();

    let mut row_runs: Vec<Vec<Point>> = Vec::new();
    for gy in row_keys {
        let mut xs = by_row.remove(&gy).unwrap();
        xs.sort_unstable();

        let mut start = 0usize;
        while start < xs.len() {
            let mut end = start;
            while end + 1 < xs.len() && xs[end + 1] == xs[end] + 1 {
                end += 1;
            }
            let y0 = origin_y + gy as f64 * cell;
            let y1 = y0 + cell;
            let run_gxs = &xs[start..=end];

            // Authentic 2-pass Danish cross-stitch:
            // Pass 1 (/ diagonals left-to-right), then Pass 2 (\ diagonals right-to-left).
            let mut local_pts: Vec<Point> = Vec::with_capacity(run_gxs.len() * 4 + 2);
            for &gx in run_gxs {
                let x0 = origin_x + gx as f64 * cell;
                let x1 = x0 + cell;
                local_pts.push(Point::new(x0, y0));
                local_pts.push(Point::new(x1, y1));
            }
            for &gx in run_gxs.iter().rev() {
                let x0 = origin_x + gx as f64 * cell;
                let x1 = x0 + cell;
                local_pts.push(Point::new(x1, y0));
                local_pts.push(Point::new(x0, y1));
            }

            let world_pts: Vec<Point> = local_pts
                .into_iter()
                .map(|p| p.rotate(angle))
                .filter(|&p| !poly.in_any_hole(p))
                .collect();
            if world_pts.len() >= 4 {
                row_runs.push(world_pts);
            }
            start = end + 1;
        }
    }

    let ordered = order_pieces_greedy(row_runs);
    connect_regions_with_interior_travel(ordered, poly, params, min_stitch, max_stitch)
}

fn collect_cross_cells(rot: &PolyWithHoles, cell: f64) -> Vec<(i32, i32)> {
    let b = rot.bounds;
    let nx = (b.width() / cell).floor() as i32;
    let ny = (b.height() / cell).floor() as i32;
    if nx <= 0 || ny <= 0 {
        return Vec::new();
    }
    let mut cells = Vec::new();
    for gy in 0..ny {
        let y0 = b.min_y + gy as f64 * cell;
        let y1 = y0 + cell;
        let ym = 0.5 * (y0 + y1);
        for gx in 0..nx {
            let x0 = b.min_x + gx as f64 * cell;
            let x1 = x0 + cell;
            let xm = 0.5 * (x0 + x1);

            let bl = Point::new(x0, y0);
            let br = Point::new(x1, y0);
            let tr = Point::new(x1, y1);
            let tl = Point::new(x0, y1);
            let c = Point::new(xm, ym);

            if rot.contains(c)
                && rot.contains(bl)
                && rot.contains(br)
                && rot.contains(tr)
                && rot.contains(tl)
                && segment_inside_polygon(bl, tr, rot)
                && segment_inside_polygon(br, tl, rot)
            {
                cells.push((gx, gy));
            }
        }
    }
    cells
}

/// Compile `FillPattern::Stipple` — continuous meandering free-motion quilting curve inside
/// the clipped polygon using a spanning-tree dual Hamiltonian cycle + Chaikin smoothing.
fn compile_stipple_fill(poly: &PolyWithHoles, params: &StitchParams) -> Vec<StitchRun> {
    let min_stitch = params.min_stitch_mm.clamp(0.20, 3.0);
    let max_stitch = params.max_stitch_mm.clamp(min_stitch + 0.5, 12.1);
    let stitch_len = params
        .stitch_length_mm
        .clamp(min_stitch.max(0.8), 2.4_f64.min(max_stitch));
    let b = poly.bounds;
    if b.is_empty() {
        return Vec::new();
    }

    let base_cell = (params.density_mm * 5.2).clamp(1.6, 5.2);
    let mut cell = base_cell;
    let mut valid_set = collect_stipple_cells(poly, cell);
    if valid_set.len() < 2 && cell > 1.1 {
        cell = (cell * 0.58).max(0.95);
        valid_set = collect_stipple_cells(poly, cell);
    }
    if valid_set.is_empty() {
        // Tiny polygon fallback: single smooth inset loop.
        return compile_contour_fill(poly, params);
    }

    // Partition valid cells into 4-connected components.
    let mut visited: HashSet<(i32, i32)> = HashSet::new();
    let mut sorted_cells: Vec<(i32, i32)> = valid_set.iter().copied().collect();
    sorted_cells.sort_unstable();

    let mut curves: Vec<Vec<Point>> = Vec::new();

    for start in sorted_cells {
        if visited.contains(&start) {
            continue;
        }
        // Extract connected component + build meandering spanning tree via deterministic DFS.
        let mut comp_cells: Vec<(i32, i32)> = Vec::new();
        let mut tree_edges: HashSet<((i32, i32), (i32, i32))> = HashSet::new();

        // Stack entries: (cell, incoming_dir_idx)
        let dirs: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
        visited.insert(start);
        comp_cells.push(start);
        let mut stack: Vec<((i32, i32), usize)> = vec![(start, 0)];

        while let Some(&(cur, prev_dir)) = stack.last() {
            // Prefer turning (meandering vermicelli bias) using deterministic hash of coords.
            let turn_bias =
                ((cur.0.wrapping_mul(31) ^ cur.1.wrapping_mul(17)).unsigned_abs() % 2) as usize;
            let cand_order = if turn_bias == 0 {
                [
                    (prev_dir + 1) % 4,
                    (prev_dir + 3) % 4,
                    prev_dir,
                    (prev_dir + 2) % 4,
                ]
            } else {
                [
                    (prev_dir + 3) % 4,
                    (prev_dir + 1) % 4,
                    prev_dir,
                    (prev_dir + 2) % 4,
                ]
            };

            let mut moved = false;
            for d_idx in cand_order {
                let (dx, dy) = dirs[d_idx];
                let nxt = (cur.0 + dx, cur.1 + dy);
                if valid_set.contains(&nxt) && !visited.contains(&nxt) {
                    // Verify bridge between adjacent cells does not cross a hole.
                    let ca = cell_center(b.min_x, b.min_y, cur, cell);
                    let cb = cell_center(b.min_x, b.min_y, nxt, cell);
                    if segment_inside_polygon(ca, cb, poly) {
                        visited.insert(nxt);
                        comp_cells.push(nxt);
                        let edge = if cur < nxt { (cur, nxt) } else { (nxt, cur) };
                        tree_edges.insert(edge);
                        stack.push((nxt, d_idx));
                        moved = true;
                        break;
                    }
                }
            }
            if !moved {
                stack.pop();
            }
        }

        // Build 2x2 sub-grid Euler-tour Hamiltonian cycle around the spanning tree!
        let loop_pts =
            build_spanning_tree_dual_cycle(b.min_x, b.min_y, cell, &comp_cells, &tree_edges);
        if loop_pts.len() < 4 {
            continue;
        }

        // Smooth into organic curved quilting meanders and guard against holes.
        let smoothed = chaikin_smooth(&loop_pts, 2, true);
        let mut closed = Vec::with_capacity(smoothed.len() + 1);
        for p in smoothed {
            if poly.contains(p) && !poly.in_any_hole(p) {
                closed.push(p);
            }
        }
        if closed.len() >= 4 {
            closed.push(closed[0]);
            let res = resample_polyline(&closed, stitch_len, false);
            let clamped = clamp_stitch_lengths(&res, min_stitch, max_stitch);
            if clamped.len() >= 4
                && clamped.iter().all(|&p| !poly.in_any_hole(p))
                && clamped
                    .windows(2)
                    .all(|w| !crosses_any_hole(w[0], w[1], poly))
            {
                curves.push(clamped);
            }
        }
    }

    if curves.is_empty() {
        return Vec::new();
    }

    let ordered = order_pieces_greedy(curves);
    connect_regions_with_interior_travel(ordered, poly, params, min_stitch, max_stitch)
}

fn cell_center(min_x: f64, min_y: f64, c: (i32, i32), cell: f64) -> Point {
    Point::new(
        min_x + (c.0 as f64 + 0.5) * cell,
        min_y + (c.1 as f64 + 0.5) * cell,
    )
}

fn collect_stipple_cells(poly: &PolyWithHoles, cell: f64) -> HashSet<(i32, i32)> {
    let b = poly.bounds;
    let nx = (b.width() / cell).floor() as i32;
    let ny = (b.height() / cell).floor() as i32;
    let mut set = HashSet::new();
    let q = cell * 0.28;
    for gy in 0..ny {
        for gx in 0..nx {
            let c = cell_center(b.min_x, b.min_y, (gx, gy), cell);
            let sw = Point::new(c.x - q, c.y - q);
            let se = Point::new(c.x + q, c.y - q);
            let ne = Point::new(c.x + q, c.y + q);
            let nw = Point::new(c.x - q, c.y + q);
            if poly.contains(c)
                && poly.contains(sw)
                && poly.contains(se)
                && poly.contains(ne)
                && poly.contains(nw)
                && segment_inside_polygon(sw, ne, poly)
                && segment_inside_polygon(se, nw, poly)
            {
                set.insert((gx, gy));
            }
        }
    }
    set
}

type GridCell = (i32, i32);
type GridEdge = (GridCell, GridCell);

/// Construct the single non-self-intersecting Hamiltonian cycle on the 2×2 sub-grid
/// dual to a spanning tree of coarse cells.
fn build_spanning_tree_dual_cycle(
    min_x: f64,
    min_y: f64,
    cell: f64,
    cells: &[GridCell],
    tree_edges: &HashSet<GridEdge>,
) -> Vec<Point> {
    // Sub-vertex coordinates: (sx, sy) where coarse cell (gx, gy) owns:
    // SW = (2*gx, 2*gy), SE = (2*gx+1, 2*gy), NE = (2*gx+1, 2*gy+1), NW = (2*gx, 2*gy+1).
    let mut adj: HashMap<(i32, i32), Vec<(i32, i32)>> = HashMap::with_capacity(cells.len() * 4);
    let mut add_edge = |u: (i32, i32), v: (i32, i32)| {
        adj.entry(u).or_default().push(v);
        adj.entry(v).or_default().push(u);
    };

    let has_tree_edge = |a: (i32, i32), b: (i32, i32)| -> bool {
        let key = if a < b { (a, b) } else { (b, a) };
        tree_edges.contains(&key)
    };

    for &(gx, gy) in cells {
        let sw = (2 * gx, 2 * gy);
        let se = (2 * gx + 1, 2 * gy);
        let ne = (2 * gx + 1, 2 * gy + 1);
        let nw = (2 * gx, 2 * gy + 1);

        // Keep cell boundary edges only where there is NO spanning-tree connection crossing them.
        if !has_tree_edge((gx, gy), (gx, gy - 1)) {
            add_edge(sw, se);
        }
        if !has_tree_edge((gx, gy), (gx + 1, gy)) {
            add_edge(se, ne);
        }
        if !has_tree_edge((gx, gy), (gx, gy + 1)) {
            add_edge(ne, nw);
        }
        if !has_tree_edge((gx, gy), (gx - 1, gy)) {
            add_edge(nw, sw);
        }

        // Add parallel bridge edges across each spanning-tree connection (directed once: +X and +Y).
        if has_tree_edge((gx, gy), (gx + 1, gy)) {
            let r_sw = (2 * (gx + 1), 2 * gy);
            let r_nw = (2 * (gx + 1), 2 * gy + 1);
            add_edge(se, r_sw);
            add_edge(ne, r_nw);
        }
        if has_tree_edge((gx, gy), (gx, gy + 1)) {
            let t_sw = (2 * gx, 2 * (gy + 1));
            let t_se = (2 * gx + 1, 2 * (gy + 1));
            add_edge(nw, t_sw);
            add_edge(ne, t_se);
        }
    }

    // Walk the single degree-2 cycle.
    let Some(&start_v) = adj.keys().min() else {
        return Vec::new();
    };
    let mut visited: HashSet<(i32, i32)> = HashSet::with_capacity(adj.len());
    let mut order: Vec<(i32, i32)> = Vec::with_capacity(adj.len());
    let mut queue = VecDeque::new();
    queue.push_back(start_v);
    visited.insert(start_v);

    while let Some(u) = queue.pop_front() {
        order.push(u);
        if let Some(neighbors) = adj.get(&u) {
            for &v in neighbors {
                if !visited.contains(&v) {
                    visited.insert(v);
                    queue.push_back(v);
                    break;
                }
            }
        }
    }

    order
        .into_iter()
        .map(|(sx, sy)| {
            Point::new(
                min_x + (sx as f64 * 0.5 + 0.25) * cell,
                min_y + (sy as f64 * 0.5 + 0.25) * cell,
            )
        })
        .collect()
}

/// Expand ONLY the outer ring of `poly` by `pull_comp_mm`, keeping holes strictly intact.
fn expand_outer_only(poly: &PolyWithHoles, pull_comp_mm: f64) -> PolyWithHoles {
    if pull_comp_mm <= 1e-5 {
        return poly.clone();
    }
    if let Some(exp_outer) = offset_ring_miter(&poly.outer, pull_comp_mm)
        && !ring_self_intersects(&exp_outer)
        && let Some(expanded) = PolyWithHoles::from_rings(exp_outer, poly.holes.clone())
    {
        return expanded;
    }
    poly.clone()
}

/// Rotate a closed polyline (where first == last) so index `start_idx` becomes index 0.
fn rotate_closed_polyline(closed: &[Point], start_idx: usize) -> Vec<Point> {
    let unique_n = closed.len().saturating_sub(1);
    if unique_n < 3 || start_idx >= unique_n {
        return closed.to_vec();
    }
    let mut out = Vec::with_capacity(unique_n + 1);
    for k in 0..unique_n {
        out.push(closed[(start_idx + k) % unique_n]);
    }
    out.push(out[0]);
    out
}

/// Greedy nearest-endpoint ordering for open or closed stitch pieces (reversing open pieces
/// or rotating closed rings when closer).
fn order_pieces_greedy(mut pieces: Vec<Vec<Point>>) -> Vec<Vec<Point>> {
    if pieces.len() <= 1 {
        return pieces;
    }
    let mut ordered = Vec::with_capacity(pieces.len());
    ordered.push(pieces.remove(0));

    while !pieces.is_empty() {
        let cur_end = *ordered.last().unwrap().last().unwrap();
        let mut best_i = 0usize;
        let mut best_rev = false;
        let mut best_rot: Option<usize> = None;
        let mut best_d = f64::INFINITY;

        for (i, p) in pieces.iter().enumerate() {
            let is_closed = p.len() >= 4 && p[0].dist(*p.last().unwrap()) < 0.05;
            if is_closed {
                let unique_n = p.len() - 1;
                for (vi, &v) in p.iter().enumerate().take(unique_n) {
                    let d = cur_end.dist_sq(v);
                    if d < best_d {
                        best_d = d;
                        best_i = i;
                        best_rev = false;
                        best_rot = Some(vi);
                    }
                }
            } else {
                let d0 = cur_end.dist_sq(p[0]);
                if d0 < best_d {
                    best_d = d0;
                    best_i = i;
                    best_rev = false;
                    best_rot = None;
                }
                let d1 = cur_end.dist_sq(*p.last().unwrap());
                if d1 < best_d {
                    best_d = d1;
                    best_i = i;
                    best_rev = true;
                    best_rot = None;
                }
            }
        }

        let mut chosen = pieces.swap_remove(best_i);
        if let Some(rot) = best_rot {
            chosen = rotate_closed_polyline(&chosen, rot);
        } else if best_rev {
            chosen.reverse();
        }
        ordered.push(chosen);
    }
    ordered
}

/// Connect ordered fill regions using shortest interior travel routing around holes so
/// no ugly jump lines cut across open holes.
fn connect_regions_with_interior_travel(
    regions: Vec<Vec<Point>>,
    poly: &PolyWithHoles,
    params: &StitchParams,
    min_stitch: f64,
    max_stitch: f64,
) -> Vec<StitchRun> {
    let ordered = order_pieces_greedy(regions);
    if ordered.is_empty() {
        return Vec::new();
    }

    let mut runs: Vec<StitchRun> = Vec::new();

    for (idx, pts) in ordered.into_iter().enumerate() {
        if pts.len() < 2 {
            continue;
        }
        if let Some(prev_run) = runs.last_mut() {
            let prev_end = *prev_run.points.last().unwrap();
            let next_start = pts[0];
            let gap = prev_end.dist(next_start);

            if gap <= 0.05 {
                // Already contiguous: join directly.
                prev_run.points.extend(pts.into_iter().skip(1));
                continue;
            }

            if gap < 2.0
                && poly.contains(prev_end.lerp(next_start, 0.5))
                && !crosses_any_hole(prev_end, next_start, poly)
            {
                // Short safe interior hop inside same run.
                prev_run.points.extend(pts);
                continue;
            }

            // Route cleanly around holes inside the polygon boundary.
            if let Some(travel) = route_interior_path(prev_end, next_start, poly, 3.0) {
                let travel_clamped = clamp_stitch_lengths(&travel, min_stitch, max_stitch);
                let safe_travel = travel_clamped.len() >= 2
                    && travel_clamped.iter().all(|&p| !poly.in_any_hole(p))
                    && travel_clamped
                        .windows(2)
                        .all(|w| !crosses_any_hole(w[0], w[1], poly));
                if safe_travel {
                    // Emit interior travel as an underlay run directly bridging prev_end -> next_start
                    // (0.0 mm gap on both ends keeps thread continuous with ZERO jumps!).
                    runs.push(StitchRun {
                        points: travel_clamped,
                        is_underlay: true,
                        lock_start: false,
                        lock_end: false,
                    });
                    runs.push(StitchRun {
                        points: pts,
                        is_underlay: false,
                        lock_start: false,
                        lock_end: false,
                    });
                    continue;
                }
            }

            // Disconnected island: lock end of previous run and start a fresh locked run.
            prev_run.lock_end = params.lock_stitches;
            runs.push(StitchRun {
                points: pts,
                is_underlay: false,
                lock_start: params.lock_stitches,
                lock_end: false,
            });
        } else {
            runs.push(StitchRun {
                points: pts,
                is_underlay: false,
                lock_start: idx == 0 && params.lock_stitches,
                lock_end: false,
            });
        }
    }

    if let Some(last) = runs.last_mut() {
        last.lock_end = params.lock_stitches;
    }

    runs
}

fn crosses_any_hole(a: Point, b: Point, poly: &PolyWithHoles) -> bool {
    poly.holes.iter().any(|h| segment_crosses_hole(a, b, h))
}
