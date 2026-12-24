//! Comprehensive unit, geometric-invariant, diagnostic, multi-hoop, and performance tests
//! for `tambour-engine`.

use std::time::Instant;

use tambour_engine::poly::{
    point_in_ring, route_interior_path, scanline_intervals, segment_crosses_hole, signed_area,
};
use tambour_engine::{
    DefaultStitchCompiler, analyze_density, apply_fabric_preset, compile_document,
    optimize_sequence, split_multi_hoop,
};
use tambour_model::*;

/// Helper: build a test `StitchObject` with explicit geometry and params.
fn make_obj(
    id: &str,
    thread_id: &str,
    geometry: ObjectGeometry,
    params: StitchParams,
) -> StitchObject {
    StitchObject {
        id: id.into(),
        name: id.into(),
        thread_id: thread_id.into(),
        visible: true,
        locked: false,
        group: None,
        geometry,
        params,
    }
}

/// Helper: build a curved 90-degree arc satin column with given inner/outer radii.
fn curved_arc_satin(inner_r: f64, outer_r: f64, steps: usize) -> SatinRail {
    let mut left_pts = Vec::with_capacity(steps + 1);
    let mut right_pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let theta = std::f64::consts::FRAC_PI_2 * (i as f64 / steps as f64);
        left_pts.push(Point::new(inner_r * theta.cos(), inner_r * theta.sin()));
        right_pts.push(Point::new(outer_r * theta.cos(), outer_r * theta.sin()));
    }
    SatinRail {
        left: BezierPath::from_polyline(&left_pts, false),
        right: BezierPath::from_polyline(&right_pts, false),
        rungs: Vec::new(),
    }
}

/// Extract consecutive `(a, b)` normal stitch pairs (breaking across jumps/trims/color changes).
fn normal_segments(plan: &CompiledPlan) -> Vec<(Point, Point)> {
    let mut segs = Vec::new();
    let mut prev: Option<Point> = None;
    for s in &plan.stitches {
        match s.op {
            StitchOp::Normal => {
                let p = s.point();
                if let Some(a) = prev {
                    segs.push((a, p));
                }
                prev = Some(p);
            }
            _ => prev = None,
        }
    }
    segs
}

/// Extract all `StitchOp::Normal` points.
fn normal_points(plan: &CompiledPlan) -> Vec<Point> {
    plan.stitches
        .iter()
        .filter(|s| s.op == StitchOp::Normal)
        .map(CompiledStitch::point)
        .collect()
}

// =============================================================================
// 1. Polygon & Path Geometry Tests
// =============================================================================

#[test]
fn poly_point_in_polygon_with_holes_and_signed_area() {
    let outer = BezierPath::rect(Point::new(0.0, 0.0), 40.0, 40.0);
    let hole = BezierPath::circle(Point::new(0.0, 0.0), 10.0);
    let polys = tambour_engine::poly::paths_to_polygons(&outer, &[hole], 0.15);
    assert_eq!(polys.len(), 1);
    let poly = &polys[0];

    assert!(signed_area(&poly.outer) > 1590.0);
    assert_eq!(poly.holes.len(), 1);
    assert!(signed_area(&poly.holes[0]) < -300.0);

    // Center is inside the hole -> NOT contained in polygon.
    assert!(!poly.contains(Point::new(0.0, 0.0)));
    assert!(poly.in_any_hole(Point::new(0.0, 0.0)));
    // Corner region (15, 15) is inside outer and outside hole.
    assert!(poly.contains(Point::new(15.0, 15.0)));
    // Outside outer.
    assert!(!poly.contains(Point::new(25.0, 0.0)));

    // `interior_point` must avoid the central hole and land strictly inside the annulus.
    let ip = poly.interior_point();
    assert!(
        poly.contains(ip),
        "interior_point {ip:?} should lie inside donut"
    );
}

#[test]
fn poly_scanline_parity_vertex_tangency_and_pull_comp() {
    let outer = BezierPath::rect(Point::new(0.0, 0.0), 30.0, 20.0);
    let hole = BezierPath::rect(Point::new(0.0, 0.0), 10.0, 8.0);
    let poly = &tambour_engine::poly::paths_to_polygons(&outer, &[hole], 0.1)[0];

    // Scanline through y = 0.0 splits into two spans around hole [-5, 5].
    let spans = scanline_intervals(poly, 0.0, 0.3, 0.05);
    assert_eq!(spans.len(), 2);
    // Outer edges expanded by 0.3 mm (-15.3 and +15.3), hole edges widened by 0.05 (-5.05 and +5.05).
    assert!((spans[0].0 - (-15.3)).abs() < 1e-4);
    assert!((spans[0].1 - (-5.05)).abs() < 1e-4);
    assert!((spans[1].0 - 5.05).abs() < 1e-4);
    assert!((spans[1].1 - 15.3).abs() < 1e-4);

    // Exact hole vertex height y = 4.0 must not break parity.
    let vertex_spans = scanline_intervals(poly, 4.0, 0.0, 0.0);
    assert!(!vertex_spans.is_empty());
    for (a, b) in vertex_spans {
        assert!(b > a);
    }
}

#[test]
fn poly_interior_travel_routing_avoids_hole() {
    let outer = BezierPath::rect(Point::new(0.0, 0.0), 44.0, 44.0);
    let hole_path = BezierPath::circle(Point::new(0.0, 0.0), 12.0);
    let poly = &tambour_engine::poly::paths_to_polygons(&outer, &[hole_path], 0.15)[0];

    let start = Point::new(-16.0, 0.0);
    let goal = Point::new(16.0, 0.0);
    let path = route_interior_path(start, goal, poly, 3.0)
        .expect("should route smoothly around central hole");
    assert!(path.len() >= 4);
    assert!(path[0].dist(start) < 1e-4);
    assert!(path.last().unwrap().dist(goal) < 1e-4);

    // Verify zero path points or segments enter the hole.
    for &p in &path {
        assert!(!poly.in_any_hole(p), "route point {p:?} landed inside hole");
    }
    for w in path.windows(2) {
        assert!(
            !segment_crosses_hole(w[0], w[1], &poly.holes[0]),
            "route segment {:?} -> {:?} crossed hole",
            w[0],
            w[1]
        );
    }
}

// =============================================================================
// 2. Satin Column Compiler Tests
// =============================================================================

#[test]
fn satin_pull_comp_and_opposite_rail_auto_reverse() {
    let left_pts = vec![Point::new(-20.0, 2.0), Point::new(20.0, 2.0)];
    let right_fwd = vec![Point::new(-20.0, -2.0), Point::new(20.0, -2.0)];
    let right_rev = vec![Point::new(20.0, -2.0), Point::new(-20.0, -2.0)];

    let mut params = StitchParams::satin_default();
    params.underlay.clear();
    params.lock_stitches = false;
    params.pull_comp_mm = 0.35;
    params.density_mm = 0.40;

    let mut doc_fwd = TambourDocument::new("fwd", "Forward Satin");
    doc_fwd.objects.push(make_obj(
        "s_fwd",
        "t_gold",
        ObjectGeometry::Satin {
            rail: SatinRail {
                left: BezierPath::from_polyline(&left_pts, false),
                right: BezierPath::from_polyline(&right_fwd, false),
                rungs: Vec::new(),
            },
        },
        params.clone(),
    ));

    let mut doc_rev = TambourDocument::new("rev", "Reversed Rail Satin");
    doc_rev.objects.push(make_obj(
        "s_rev",
        "t_gold",
        ObjectGeometry::Satin {
            rail: SatinRail {
                left: BezierPath::from_polyline(&left_pts, false),
                right: BezierPath::from_polyline(&right_rev, false),
                rungs: Vec::new(),
            },
        },
        params,
    ));

    let plan_fwd = compile_document(&doc_fwd).unwrap();
    let plan_rev = compile_document(&doc_rev).unwrap();

    // Auto-reversing the backwards right rail must produce identical satin geometry!
    assert_eq!(
        plan_fwd.metrics.total_stitches,
        plan_rev.metrics.total_stitches
    );
    assert!(plan_fwd.metrics.total_stitches >= 95);

    // Pull comp 0.35 mm outward on both sides of [-2.0, +2.0] -> [-2.35, +2.35] => height 4.70 mm!
    assert!(
        (plan_fwd.metrics.height_mm - 4.70).abs() < 0.05,
        "expected pull-compensated width ~4.70 mm, got {:.3} mm",
        plan_fwd.metrics.height_mm
    );
    assert!((plan_rev.metrics.height_mm - 4.70).abs() < 0.05);
}

#[test]
fn satin_explicit_rungs_control_stitch_direction() {
    // Parallel rails from x = -20..20, y = +/-2.5, with an angled rung tilting stitches forward.
    let rail = SatinRail {
        left: BezierPath::from_polyline(&[Point::new(-20.0, 2.5), Point::new(20.0, 2.5)], false),
        right: BezierPath::from_polyline(&[Point::new(-20.0, -2.5), Point::new(20.0, -2.5)], false),
        rungs: vec![SatinRung {
            left: Point::new(-4.0, 2.5),
            right: Point::new(4.0, -2.5),
        }],
    };

    let mut params = StitchParams::satin_default();
    params.underlay.clear();
    params.lock_stitches = false;
    params.pull_comp_mm = 0.0;
    params.auto_split_mm = 0.0;

    let mut doc = TambourDocument::new("rungs", "Rung Satin");
    doc.objects.push(make_obj(
        "s_rung",
        "t_navy",
        ObjectGeometry::Satin { rail },
        params,
    ));
    let plan = compile_document(&doc).unwrap();

    // Crossing stitches near x = 0 must tilt cleanly along the rung ((-4, 2.5) -> (4, -2.5) => dx ≈ 8 mm)!
    let max_tilt_dx = normal_segments(&plan)
        .into_iter()
        .filter(|(a, b)| (a.y - b.y).abs() > 4.0 && (a.x + b.x).abs() < 8.0)
        .map(|(a, b)| (b.x - a.x).abs())
        .fold(0.0_f64, f64::max);

    assert!(
        max_tilt_dx > 7.5,
        "expected tilted stitches synchronized to explicit rung (got max dx = {max_tilt_dx:.2} mm)"
    );
}

#[test]
fn satin_short_stitch_corners_reduces_inner_density_and_insets_alternating_drops() {
    // Tight inner bend: inner radius 2.5 mm, outer radius 8.5 mm (6 mm wide curved satin!).
    let rail = curved_arc_satin(2.5, 8.5, 24);
    let mut base_params = StitchParams::satin_default();
    base_params.underlay.clear();
    base_params.lock_stitches = false;
    base_params.pull_comp_mm = 0.0;
    base_params.density_mm = 0.40;
    base_params.auto_split_mm = 0.0;

    let mut p_on = base_params.clone();
    p_on.short_stitch_corners = true;
    let mut p_off = base_params;
    p_off.short_stitch_corners = false;

    let mut doc_on = TambourDocument::new("ss_on", "Short Stitch On");
    doc_on.objects.push(make_obj(
        "arc",
        "t_crimson",
        ObjectGeometry::Satin { rail: rail.clone() },
        p_on,
    ));
    let mut doc_off = TambourDocument::new("ss_off", "Short Stitch Off");
    doc_off.objects.push(make_obj(
        "arc",
        "t_crimson",
        ObjectGeometry::Satin { rail },
        p_off,
    ));

    let plan_on = compile_document(&doc_on).unwrap();
    let plan_off = compile_document(&doc_off).unwrap();

    // With short-stitch enabled, alternating inner drops pull inward to radius ~4.0–5.0 mm
    // instead of piling up at radius 2.5 mm.
    let mid_band_on = normal_points(&plan_on)
        .into_iter()
        .filter(|p| {
            let r = p.len();
            r > 3.2 && r < 6.5
        })
        .count();
    let mid_band_off = normal_points(&plan_off)
        .into_iter()
        .filter(|p| {
            let r = p.len();
            r > 3.2 && r < 6.5
        })
        .count();

    assert!(
        mid_band_on >= 6,
        "expected alternating shortened stitches inset into column body (got {mid_band_on})"
    );
    assert_eq!(
        mid_band_off, 0,
        "without short-stitch, all drops should sit on inner/outer rails"
    );
    assert!(
        plan_on.metrics.max_density_per_mm2 <= plan_off.metrics.max_density_per_mm2,
        "short-stitching must not increase peak density (on={} vs off={})",
        plan_on.metrics.max_density_per_mm2,
        plan_off.metrics.max_density_per_mm2
    );
}

#[test]
fn satin_auto_split_splits_wide_spans_with_stagger() {
    // 14 mm wide satin bar with auto_split_mm = 7.5 mm.
    let rail = SatinRail::from_centerline(&[Point::new(-18.0, 0.0), Point::new(18.0, 0.0)], 14.0);
    let mut params = StitchParams::satin_default();
    params.underlay.clear();
    params.lock_stitches = false;
    params.pull_comp_mm = 0.0;
    params.auto_split_mm = 7.5;
    params.max_stitch_mm = 12.0;

    let mut doc = TambourDocument::new("autosplit", "Wide Auto-Split Satin");
    doc.objects.push(make_obj(
        "wide",
        "t_gold",
        ObjectGeometry::Satin { rail },
        params,
    ));
    let plan = compile_document(&doc).unwrap();

    // Every single stitch segment must respect auto_split_mm = 7.5 mm!
    for (a, b) in normal_segments(&plan) {
        let len = a.dist(b);
        assert!(
            len <= 7.55,
            "stitch segment {a:?} -> {b:?} length {len:.2} mm exceeded auto_split_mm=7.5"
        );
    }

    // Interior split drops should be staggered across distinct Y coordinates (not one rigid line).
    let mut split_ys: Vec<f64> = normal_points(&plan)
        .into_iter()
        .filter(|p| p.y.abs() < 5.5)
        .map(|p| (p.y * 10.0).round() / 10.0)
        .collect();
    split_ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
    split_ys.dedup();
    assert!(
        split_ys.len() >= 4,
        "expected staggered auto-split drops across multiple Y offsets (got {split_ys:?})"
    );
}

// =============================================================================
// 3. All 7 Fill Patterns + Hole Safety Tests
// =============================================================================

#[test]
fn fill_all_seven_patterns_zero_stitches_inside_holes() {
    let outer = BezierPath::rect(Point::new(0.0, 0.0), 50.0, 40.0);
    let hole = BezierPath::circle(Point::new(0.0, 0.0), 7.0);
    let hole_ring = tambour_engine::poly::clean_ring(&hole.flatten(0.1)[0]);

    let patterns = [
        FillPattern::TatamiStandard,
        FillPattern::TatamiBrick,
        FillPattern::Wave,
        FillPattern::Contour,
        FillPattern::Ripple,
        FillPattern::CrossStitch,
        FillPattern::Stipple,
    ];

    let mut signatures: Vec<(FillPattern, usize, f64)> = Vec::new();

    for pattern in patterns {
        let mut params = StitchParams::fill_default(18.0);
        params.density_mm = 0.50;
        params.stitch_length_mm = 3.2;
        params.underlay = vec![UnderlayKind::EdgeRun];
        params.lock_stitches = true;

        let mut doc = TambourDocument::new(format!("fill_{pattern:?}"), format!("{pattern:?}"));
        doc.hoop = HoopSpec::hoop_100x100();
        doc.objects.push(make_obj(
            "filled",
            "t_forest",
            ObjectGeometry::Fill {
                outer: outer.clone(),
                holes: vec![hole.clone()],
                pattern,
            },
            params,
        ));

        let plan = compile_document(&doc).unwrap();
        let pts = normal_points(&plan);
        assert!(
            pts.len() >= 60,
            "pattern {pattern:?} produced too few stitches ({})",
            pts.len()
        );

        // ZERO normal stitches inside the hole (both polygon and analytical r=7.0 mm circle)!
        for &p in &pts {
            assert!(
                !point_in_ring(p, &hole_ring) && p.len() >= 6.95,
                "pattern {pattern:?} emitted stitch {p:?} (r={:.3}) INSIDE the hole!",
                p.len()
            );
        }

        // ZERO normal stitch segments crossing through the hole!
        for (a, b) in normal_segments(&plan) {
            assert!(
                !segment_crosses_hole(a, b, &hole_ring),
                "pattern {pattern:?} emitted stitch segment {a:?} -> {b:?} crossing through the hole!"
            );
            assert!(
                a.dist(b) <= 12.1,
                "pattern {pattern:?} emitted unsplit long stitch {:.2} mm",
                a.dist(b)
            );
        }

        signatures.push((pattern, pts.len(), plan.metrics.total_thread_m));
    }

    // Verify patterns are genuinely distinct (at least 6 distinct thread-length / stitch signatures).
    let mut unique_lens = Vec::new();
    for &(_, count, len) in &signatures {
        let key = (count, (len * 100.0).round() as i64);
        if !unique_lens.contains(&key) {
            unique_lens.push(key);
        }
    }
    assert!(
        unique_lens.len() >= 6,
        "expected distinct geometry across fill patterns, got {signatures:?}"
    );
}

#[test]
fn fill_tatami_island_decomposition_routes_around_hole_without_jumps() {
    let outer = BezierPath::rect(Point::new(0.0, 0.0), 46.0, 46.0);
    let hole = BezierPath::circle(Point::new(0.0, 0.0), 9.0);
    let hole_ring = tambour_engine::poly::clean_ring(&hole.flatten(0.1)[0]);

    let mut params = StitchParams::fill_default(0.0);
    params.underlay.clear();
    params.density_mm = 0.55;
    params.stitch_length_mm = 3.5;

    let mut doc = TambourDocument::new("donut", "Donut Fill");
    doc.objects.push(make_obj(
        "donut",
        "t_navy",
        ObjectGeometry::Fill {
            outer,
            holes: vec![hole],
            pattern: FillPattern::TatamiStandard,
        },
        params,
    ));

    let plan = compile_document(&doc).unwrap();
    // Only the initial entry jump to start the object — NO mid-fill jumps cutting across the hole!
    assert_eq!(
        plan.metrics.jump_count, 1,
        "expected continuous interior travel around hole with 0 internal jumps (got {} jumps)",
        plan.metrics.jump_count
    );
    for (a, b) in normal_segments(&plan) {
        assert!(!segment_crosses_hole(a, b, &hole_ring));
    }
}

#[test]
fn fill_cross_stitch_produces_both_diagonal_orientations() {
    let outer = BezierPath::rect(Point::new(0.0, 0.0), 24.0, 24.0);
    let mut params = StitchParams::fill_default(0.0);
    params.underlay.clear();
    params.lock_stitches = false;
    params.density_mm = 0.45;

    let mut doc = TambourDocument::new("xstitch", "Cross Stitch");
    doc.objects.push(make_obj(
        "xs",
        "t_crimson",
        ObjectGeometry::Fill {
            outer,
            holes: Vec::new(),
            pattern: FillPattern::CrossStitch,
        },
        params,
    ));

    let plan = compile_document(&doc).unwrap();
    let mut pos_diag = 0usize;
    let mut neg_diag = 0usize;
    for (a, b) in normal_segments(&plan) {
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        if dx.abs() > 1.0 && dy.abs() > 1.0 {
            if dx * dy > 0.0 {
                pos_diag += 1;
            } else {
                neg_diag += 1;
            }
        }
    }
    assert!(
        pos_diag >= 25,
        "expected '/' diagonal stitches, got {pos_diag}"
    );
    assert!(
        neg_diag >= 25,
        "expected '\\' diagonal stitches, got {neg_diag}"
    );
    assert_eq!(
        pos_diag, neg_diag,
        "every cross-stitch cell must have both '/' and '\\' passes"
    );
}

#[test]
fn fill_tatami_brick_differs_from_standard() {
    let outer = BezierPath::rect(Point::new(0.0, 0.0), 30.0, 20.0);
    let mut p = StitchParams::fill_default(0.0);
    p.underlay.clear();
    p.lock_stitches = false;

    let mut doc_std = TambourDocument::new("std", "Standard");
    doc_std.objects.push(make_obj(
        "f",
        "t_navy",
        ObjectGeometry::Fill {
            outer: outer.clone(),
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        p.clone(),
    ));
    let mut doc_brick = TambourDocument::new("brick", "Brick");
    doc_brick.objects.push(make_obj(
        "f",
        "t_navy",
        ObjectGeometry::Fill {
            outer,
            holes: Vec::new(),
            pattern: FillPattern::TatamiBrick,
        },
        p,
    ));

    let p_std = normal_points(&compile_document(&doc_std).unwrap());
    let p_brick = normal_points(&compile_document(&doc_brick).unwrap());
    assert_ne!(p_std, p_brick);
}

// =============================================================================
// 4. All 6 Run Styles Tests
// =============================================================================

#[test]
fn run_all_six_styles_distinct_and_authentic() {
    let line = BezierPath::from_polyline(&[Point::new(-20.0, 0.0), Point::new(20.0, 0.0)], false);
    let circle = BezierPath::circle(Point::new(0.0, 0.0), 16.0);

    let compile_style = |path: &BezierPath, style: RunStyle, width: f64| {
        let mut params = StitchParams::run_default();
        params.lock_stitches = false;
        params.stitch_length_mm = 2.5;
        params.motif_id = Some("star_8".into());
        let mut doc = TambourDocument::new(format!("run_{style:?}"), format!("{style:?}"));
        doc.objects.push(make_obj(
            "r",
            "t_espresso",
            ObjectGeometry::Run {
                path: path.clone(),
                style,
                width_mm: width,
            },
            params,
        ));
        compile_document(&doc).unwrap()
    };

    let single = compile_style(&line, RunStyle::Single, 2.0);
    let bean = compile_style(&line, RunStyle::TripleBean, 2.0);
    let back = compile_style(&line, RunStyle::Backstitch, 2.0);
    let stem = compile_style(&line, RunStyle::StemStitch, 2.6);
    let border = compile_style(&circle, RunStyle::SatinBorder, 3.2);
    let motif = compile_style(&line, RunStyle::MotifRun, 4.0);

    // Single on 40 mm @ 2.5 mm step -> ~17 stitches.
    assert!((15..=20).contains(&single.metrics.total_stitches));

    // TripleBean is 3-ply forward-back-forward -> ~3× single stitches!
    assert!(
        bean.metrics.total_stitches >= single.metrics.total_stitches * 2 + 10,
        "TripleBean ({}) should be ~3× Single ({})",
        bean.metrics.total_stitches,
        single.metrics.total_stitches
    );

    // Backstitch overlaps -> roughly 2× stitches of Single.
    assert!(
        back.metrics.total_stitches > single.metrics.total_stitches + 10,
        "Backstitch ({}) should exceed Single ({})",
        back.metrics.total_stitches,
        single.metrics.total_stitches
    );

    // StemStitch spans cross-width (~width_mm * 0.72 * 2 ≈ 1.87 mm).
    assert!(
        stem.metrics.height_mm >= 1.4 && stem.metrics.height_mm <= 3.0,
        "StemStitch width should match botanical stalk width, got {:.2} mm",
        stem.metrics.height_mm
    );

    // SatinBorder on a r=16 mm circle with width=3.2 mm -> outer diameter ≈ 35.2 mm!
    assert!(
        border.metrics.width_mm > 34.0 && border.metrics.height_mm > 34.0,
        "SatinBorder circle expected diameter ~35.2 mm, got {:.1}×{:.1}",
        border.metrics.width_mm,
        border.metrics.height_mm
    );
    assert!(border.metrics.total_stitches > 150);

    // MotifRun produces clean stitches.
    assert!(motif.metrics.total_stitches >= 12);
}

// =============================================================================
// 5. All Underlay Kinds & Lock Stitches Tests
// =============================================================================

#[test]
fn underlay_all_kinds_on_satin_and_fill_with_holes() {
    let rail = SatinRail::from_centerline(&[Point::new(-18.0, 0.0), Point::new(18.0, 0.0)], 5.0);
    let outer = BezierPath::rect(Point::new(0.0, 0.0), 40.0, 34.0);
    let hole = BezierPath::circle(Point::new(0.0, 0.0), 6.0);
    let hole_ring = tambour_engine::poly::clean_ring(&hole.flatten(0.1)[0]);

    let kinds = [
        UnderlayKind::None,
        UnderlayKind::CenterRun,
        UnderlayKind::EdgeRun,
        UnderlayKind::ZigZag,
        UnderlayKind::DoubleZigZag,
        UnderlayKind::Tatami,
        UnderlayKind::Contour,
    ];

    let mut satin_zz = 0usize;
    let mut satin_dzz = 0usize;

    for kind in kinds {
        // Test on Satin
        let mut sp = StitchParams::satin_default();
        sp.underlay = vec![kind];
        let mut sdoc = TambourDocument::new("su", "Satin Underlay");
        sdoc.objects.push(make_obj(
            "s",
            "t_navy",
            ObjectGeometry::Satin { rail: rail.clone() },
            sp,
        ));
        let splan = compile_document(&sdoc).unwrap();
        let su_count = splan
            .stitches
            .iter()
            .filter(|s| s.op == StitchOp::Normal && s.is_underlay)
            .count();

        if kind == UnderlayKind::None {
            assert_eq!(su_count, 0);
        } else {
            assert!(
                su_count >= 5,
                "satin underlay {kind:?} should emit >= 5 underlay stitches (got {su_count})"
            );
        }
        if kind == UnderlayKind::ZigZag {
            satin_zz = su_count;
        }
        if kind == UnderlayKind::DoubleZigZag {
            satin_dzz = su_count;
        }

        // Test on Fill with hole
        let mut fp = StitchParams::fill_default(0.0);
        fp.underlay = vec![kind];
        let mut fdoc = TambourDocument::new("fu", "Fill Underlay");
        fdoc.objects.push(make_obj(
            "f",
            "t_forest",
            ObjectGeometry::Fill {
                outer: outer.clone(),
                holes: vec![hole.clone()],
                pattern: FillPattern::TatamiStandard,
            },
            fp,
        ));
        let fplan = compile_document(&fdoc).unwrap();
        let fu_pts: Vec<Point> = fplan
            .stitches
            .iter()
            .filter(|s| s.op == StitchOp::Normal && s.is_underlay)
            .map(CompiledStitch::point)
            .collect();

        if kind != UnderlayKind::None {
            assert!(
                fu_pts.len() >= 5,
                "fill underlay {kind:?} should emit underlay stitches (got {})",
                fu_pts.len()
            );
        }
        for p in fu_pts {
            assert!(
                !point_in_ring(p, &hole_ring),
                "fill underlay {kind:?} emitted stitch {p:?} inside hole!"
            );
        }
    }

    assert!(
        satin_dzz > satin_zz,
        "DoubleZigZag ({satin_dzz}) must emit more underlay stitches than ZigZag ({satin_zz})"
    );
}

#[test]
fn lock_stitches_emit_tie_in_and_tie_off_without_tiny_stitch_warnings() {
    let path = BezierPath::from_polyline(&[Point::new(-15.0, 0.0), Point::new(15.0, 0.0)], false);

    let mut p_locked = StitchParams::run_default();
    p_locked.lock_stitches = true;
    let mut p_unlocked = StitchParams::run_default();
    p_unlocked.lock_stitches = false;

    let mut d_locked = TambourDocument::new("l", "Locked");
    d_locked.objects.push(make_obj(
        "r",
        "t_navy",
        ObjectGeometry::Run {
            path: path.clone(),
            style: RunStyle::Single,
            width_mm: 1.0,
        },
        p_locked,
    ));

    let mut d_unlocked = TambourDocument::new("u", "Unlocked");
    d_unlocked.objects.push(make_obj(
        "r",
        "t_navy",
        ObjectGeometry::Run {
            path,
            style: RunStyle::Single,
            width_mm: 1.0,
        },
        p_unlocked,
    ));

    let plan_l = compile_document(&d_locked).unwrap();
    let plan_u = compile_document(&d_unlocked).unwrap();

    // Tie-in (+2 extra drops) + Tie-off (+3 extra drops) = +5 micro lock stitches!
    assert_eq!(
        plan_l.metrics.total_stitches,
        plan_u.metrics.total_stitches + 5,
        "expected 5 additional micro lock stitches (tie-in + tie-off)"
    );
    assert!(
        !plan_l.warnings.iter().any(|w| w.code == "TINY_STITCHES"),
        "lock stitches must not trigger false TINY_STITCHES warnings: {:?}",
        plan_l.warnings
    );
}

// =============================================================================
// 6. Sequence Optimizer, Smart Transitions & Color Stops Tests
// =============================================================================

#[test]
fn optimizer_minimizes_color_changes_and_respects_z_order() {
    // Part A: 6 disjoint objects alternating 3 colors -> 5 changes reduced to 2!
    let mut doc = TambourDocument::new("opt", "Optimize Colors");
    let positions = [
        ("o0", "t_crimson", -35.0, 0.0),
        ("o1", "t_navy", 35.0, 0.0),
        ("o2", "t_gold", -10.0, 25.0),
        ("o3", "t_crimson", -25.0, 0.0),
        ("o4", "t_navy", 25.0, 0.0),
        ("o5", "t_gold", 10.0, 25.0),
    ];
    for (id, tid, x, y) in positions {
        doc.objects.push(make_obj(
            id,
            tid,
            ObjectGeometry::Fill {
                outer: BezierPath::rect(Point::new(x, y), 6.0, 6.0),
                holes: Vec::new(),
                pattern: FillPattern::TatamiStandard,
            },
            StitchParams::fill_default(0.0),
        ));
    }

    let before = compile_document(&doc).unwrap();
    assert_eq!(before.metrics.color_changes, 5);

    let optimized = optimize_sequence(&doc);
    let after = compile_document(&optimized).unwrap();
    assert_eq!(
        after.metrics.color_changes, 2,
        "expected 3 unique colors -> 2 color changes after optimization"
    );
    assert_eq!(after.color_stops.len(), 3);

    // Part B: Z-order dependency check: base(navy) -> middle(gold) -> top(navy), all overlapping at (0,0).
    let mut stacked = TambourDocument::new("stack", "Stacked Z-Order");
    stacked.objects.push(make_obj(
        "base_navy",
        "t_navy",
        ObjectGeometry::Fill {
            outer: BezierPath::rect(Point::new(0.0, 0.0), 30.0, 30.0),
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        StitchParams::fill_default(0.0),
    ));
    stacked.objects.push(make_obj(
        "mid_gold",
        "t_gold",
        ObjectGeometry::Fill {
            outer: BezierPath::rect(Point::new(0.0, 0.0), 20.0, 20.0),
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        StitchParams::fill_default(45.0),
    ));
    stacked.objects.push(make_obj(
        "top_navy",
        "t_navy",
        ObjectGeometry::Fill {
            outer: BezierPath::rect(Point::new(0.0, 0.0), 10.0, 10.0),
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        StitchParams::fill_default(90.0),
    ));

    let opt_stacked = optimize_sequence(&stacked);
    let ids: Vec<&str> = opt_stacked.objects.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["base_navy", "mid_gold", "top_navy"],
        "overlapping layers MUST preserve exact z-order!"
    );
}

#[test]
fn transitions_short_hop_vs_long_trim_and_color_stops() {
    let mut doc = TambourDocument::new("trans", "Transitions");
    let mut p = StitchParams::run_default();
    p.lock_stitches = true;
    p.trim_after = true;

    // Two same-color runs separated by 1.2 mm (< 2.0 mm -> short travel, NO trim/jump between them!)
    doc.objects.push(make_obj(
        "r1",
        "t_navy",
        ObjectGeometry::Run {
            path: BezierPath::from_polyline(
                &[Point::new(-20.0, 0.0), Point::new(-10.0, 0.0)],
                false,
            ),
            style: RunStyle::Single,
            width_mm: 1.0,
        },
        p.clone(),
    ));
    doc.objects.push(make_obj(
        "r2",
        "t_navy",
        ObjectGeometry::Run {
            path: BezierPath::from_polyline(&[Point::new(-8.8, 0.0), Point::new(0.0, 0.0)], false),
            style: RunStyle::Single,
            width_mm: 1.0,
        },
        p.clone(),
    ));
    // Third same-color run 12 mm away -> MUST emit Trim + Jump!
    doc.objects.push(make_obj(
        "r3",
        "t_navy",
        ObjectGeometry::Run {
            path: BezierPath::from_polyline(&[Point::new(12.0, 0.0), Point::new(22.0, 0.0)], false),
            style: RunStyle::Single,
            width_mm: 1.0,
        },
        p.clone(),
    ));
    // Fourth object in a different color -> ColorChange!
    doc.objects.push(make_obj(
        "r4",
        "t_crimson",
        ObjectGeometry::Run {
            path: BezierPath::from_polyline(
                &[Point::new(-10.0, 10.0), Point::new(10.0, 10.0)],
                false,
            ),
            style: RunStyle::Single,
            width_mm: 1.0,
        },
        p,
    ));

    let plan = compile_document(&doc).unwrap();
    // Jumps: 1 initial (r1), 0 between r1->r2 (short hop!), 1 before r3, 1 for r4 = 3 jumps total!
    assert_eq!(plan.metrics.jump_count, 3);
    assert_eq!(plan.metrics.color_changes, 1);
    assert_eq!(plan.color_stops.len(), 2);

    let sum_stitches: usize = plan.color_stops.iter().map(|c| c.stitch_count).sum();
    assert_eq!(sum_stitches, plan.metrics.total_stitches);

    let sum_thread: f64 = plan.color_stops.iter().map(|c| c.thread_length_m).sum();
    assert!((sum_thread - plan.metrics.total_thread_m).abs() < 1e-4);

    for stop in &plan.color_stops {
        assert!(stop.start_stitch <= stop.end_stitch);
        assert!(stop.end_stitch < plan.stitches.len());
    }
}

// =============================================================================
// 7. Density Analyzer & Diagnostics Tests
// =============================================================================

#[test]
fn density_hotspots_caution_danger_and_diagnostics() {
    let mut plan = CompiledPlan::empty(
        "Density Torture",
        HoopSpec::hoop_100x100(),
        FabricType::RawLinen,
    );
    plan.stitches
        .push(CompiledStitch::color_change(0.0, 0.0, 0));

    // Cell (5, 5): 7 penetrations -> Caution (>= 6.0, < 9.0)
    plan.stitches.push(CompiledStitch::jump(5.1, 5.1, Some(0)));
    for i in 0..7 {
        let off = 0.1 + (i as f64) * 0.1;
        plan.stitches
            .push(CompiledStitch::normal(5.0 + off, 5.5, Some(0), false));
    }

    // Cell (15, 15): 11 penetrations -> Danger (>= 9.0 needle-break risk!)
    plan.stitches
        .push(CompiledStitch::jump(15.1, 15.1, Some(0)));
    for i in 0..11 {
        let off = 0.05 + (i as f64) * 0.08;
        plan.stitches
            .push(CompiledStitch::normal(15.0 + off, 15.5, Some(0), false));
    }

    // Long unsplit stitch (> 12.1 mm) and hoop overflow (> 50 mm from origin)
    plan.stitches
        .push(CompiledStitch::normal(65.0, 15.5, Some(0), false));
    plan.stitches
        .push(CompiledStitch::trim(65.0, 15.5, Some(0)));
    plan.stitches.push(CompiledStitch::end(65.0, 15.5));

    analyze_density(&mut plan);

    assert_eq!(plan.density_grid.cell_mm, 1.0);
    assert!(plan.metrics.max_density_per_mm2 >= 11.0);

    let has_danger = plan
        .hotspots
        .iter()
        .any(|h| h.severity == WarningSeverity::Danger && (h.x - 15.5).abs() < 0.6);
    let has_caution = plan
        .hotspots
        .iter()
        .any(|h| h.severity == WarningSeverity::Caution && (h.x - 5.5).abs() < 0.6);
    assert!(has_danger, "expected Danger hotspot at (15.5, 15.5)");
    assert!(has_caution, "expected Caution hotspot at (5.5, 5.5)");

    let codes: Vec<&str> = plan.warnings.iter().map(|w| w.code.as_str()).collect();
    assert!(codes.contains(&"DENSITY_DANGER"), "codes={codes:?}");
    assert!(codes.contains(&"DENSITY_CAUTION"), "codes={codes:?}");
    assert!(codes.contains(&"TINY_STITCHES"), "codes={codes:?}");
    assert!(codes.contains(&"LONG_STITCHES"), "codes={codes:?}");
    assert!(codes.contains(&"HOOP_OVERFLOW"), "codes={codes:?}");
    assert!(plan.metrics.exceeds_hoop);

    // Check 800 SPM time formula: stitches/800 + (15*cc + 4*trims)/60.
    let expected_min = plan.metrics.total_stitches as f64 / 800.0
        + (plan.metrics.color_changes as f64 * 15.0 + plan.metrics.trim_count as f64 * 4.0) / 60.0;
    assert!((plan.metrics.estimated_minutes_800spm - expected_min).abs() < 1e-9);
}

// =============================================================================
// 8. Multi-Hoop Splitter Tests
// =============================================================================

#[test]
fn multihoop_split_280x180_into_130x180_with_registration_crosses() {
    // Construct a 280 × 170 mm jacket-back banner design across multiple colors & elements.
    let mut doc = TambourDocument::new("jacket-back", "Jacket Back Banner");
    doc.hoop = HoopSpec::hoop_360x260();

    // Left, center, right crests + top & bottom wide satin bars spanning x in [-140, +140], y in [-85, +85].
    for (idx, cx) in [-115.0, 0.0, 115.0].iter().enumerate() {
        let mut fp = StitchParams::fill_default(20.0);
        fp.density_mm = 0.65;
        fp.underlay = vec![UnderlayKind::EdgeRun];
        doc.objects.push(make_obj(
            &format!("panel_{idx}"),
            if idx == 1 { "t_crimson" } else { "t_navy" },
            ObjectGeometry::Fill {
                outer: BezierPath::rect(Point::new(*cx, 0.0), 48.0, 140.0),
                holes: Vec::new(),
                pattern: FillPattern::TatamiStandard,
            },
            fp,
        ));
    }

    // Wide top and bottom gold satin ribbons spanning [-140, +140] at y = +/-82 mm.
    let mut sp = StitchParams::satin_default();
    sp.density_mm = 0.55;
    sp.underlay = vec![UnderlayKind::CenterRun];
    doc.objects.push(make_obj(
        "top_ribbon",
        "t_gold",
        ObjectGeometry::Satin {
            rail: SatinRail::from_centerline(
                &[Point::new(-140.0, 82.0), Point::new(140.0, 82.0)],
                5.0,
            ),
        },
        sp.clone(),
    ));
    doc.objects.push(make_obj(
        "bot_ribbon",
        "t_gold",
        ObjectGeometry::Satin {
            rail: SatinRail::from_centerline(
                &[Point::new(-140.0, -82.0), Point::new(140.0, -82.0)],
                5.0,
            ),
        },
        sp,
    ));

    let plan = compile_document(&doc).unwrap();
    assert!(plan.metrics.width_mm >= 278.0);
    assert!(plan.metrics.height_mm >= 165.0);

    let target = HoopSpec::hoop_130x180();
    let tiles = split_multi_hoop(&plan, &target, 15.0).unwrap();

    assert!(
        tiles.len() >= 3,
        "expected at least 3 tiles for 280 mm wide design in 130×180 mm hoop, got {}",
        tiles.len()
    );

    for tile in &tiles {
        assert_eq!(tile.hoop.id, target.id);
        assert!(
            !tile.plan.metrics.exceeds_hoop,
            "tile '{}' ({:.1}×{:.1} mm, bounds={:?}) must fit cleanly inside 130×180 mm hoop!",
            tile.label,
            tile.plan.metrics.width_mm,
            tile.plan.metrics.height_mm,
            tile.plan.metrics.bounds
        );
        assert!(tile.plan.metrics.total_stitches > 0);
        assert!(!tile.plan.color_stops.is_empty());
        assert!(
            tile.registration_marks.len() >= 2,
            "tile '{}' must have at least 2 alignment registration crosses (got {})",
            tile.label,
            tile.registration_marks.len()
        );

        // Verify each registration mark actually has stitched cross arms (~6 mm span) in the tile plan!
        let pts = normal_points(&tile.plan);
        for &m in &tile.registration_marks {
            let near_left = pts
                .iter()
                .any(|p| p.dist(Point::new(m.x - 3.0, m.y)) < 0.25);
            let near_right = pts
                .iter()
                .any(|p| p.dist(Point::new(m.x + 3.0, m.y)) < 0.25);
            let near_top = pts
                .iter()
                .any(|p| p.dist(Point::new(m.x, m.y + 3.0)) < 0.25);
            let near_bot = pts
                .iter()
                .any(|p| p.dist(Point::new(m.x, m.y - 3.0)) < 0.25);
            assert!(
                near_left && near_right && near_top && near_bot,
                "tile '{}' registration cross at {m:?} missing stitched 6mm arms",
                tile.label
            );
        }
    }

    // Verify adjacent tiles share matching world-coordinate registration marks (< 0.01 mm error)!
    let mut shared_pairs = 0usize;
    for i in 0..tiles.len() {
        for j in (i + 1)..tiles.len() {
            let adj = (tiles[i].row == tiles[j].row && tiles[i].col.abs_diff(tiles[j].col) == 1)
                || (tiles[i].col == tiles[j].col && tiles[i].row.abs_diff(tiles[j].row) == 1);
            if adj {
                let mut matches = 0usize;
                for &ma in &tiles[i].registration_marks {
                    let wa = Point::new(ma.x + tiles[i].offset_x, ma.y + tiles[i].offset_y);
                    for &mb in &tiles[j].registration_marks {
                        let wb = Point::new(mb.x + tiles[j].offset_x, mb.y + tiles[j].offset_y);
                        if wa.dist(wb) < 0.01 {
                            matches += 1;
                        }
                    }
                }
                assert!(
                    matches >= 2,
                    "adjacent tiles {} and {} must share 2 aligned registration crosses (matched {matches})",
                    tiles[i].label,
                    tiles[j].label
                );
                shared_pairs += 1;
            }
        }
    }
    assert!(shared_pairs >= 2);
}

#[test]
fn multihoop_single_tile_and_error_cases() {
    let mut doc = TambourDocument::new("small", "Small Patch");
    doc.objects.push(make_obj(
        "sq",
        "t_ivory",
        ObjectGeometry::Fill {
            outer: BezierPath::rect(Point::new(0.0, 0.0), 30.0, 30.0),
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        StitchParams::fill_default(0.0),
    ));
    let plan = compile_document(&doc).unwrap();
    let tiles = split_multi_hoop(&plan, &HoopSpec::hoop_130x180(), 15.0).unwrap();
    assert_eq!(tiles.len(), 1);
    assert!(tiles[0].registration_marks.is_empty());

    // Negative overlap -> error
    assert!(split_multi_hoop(&plan, &HoopSpec::hoop_130x180(), -5.0).is_err());

    // Impossibly tiny hoop -> error
    let tiny_hoop = HoopSpec {
        id: "tiny".into(),
        name: "Tiny".into(),
        brand: "Test".into(),
        width_mm: 10.0,
        height_mm: 10.0,
        corner_radius_mm: 1.0,
        shape: HoopShape::Rectangle,
    };
    assert!(split_multi_hoop(&plan, &tiny_hoop, 5.0).is_err());
}

// =============================================================================
// 9. Fabric Presets, Text/Motif Integration & DefaultStitchCompiler Trait
// =============================================================================

#[test]
fn fabric_preset_and_trait_impl_with_text_and_motif() {
    let mut doc = TambourDocument::new("pique", "Polo Crest");
    doc.objects.push(make_obj(
        "badge",
        "t_gold",
        ObjectGeometry::Fill {
            outer: BezierPath::circle(Point::new(0.0, 0.0), 22.0),
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        StitchParams {
            underlay: Vec::new(),
            ..StitchParams::default()
        },
    ));
    doc.objects.push(make_obj(
        "title",
        "t_ivory",
        ObjectGeometry::Text {
            text: "AGB".into(),
            font_id: "atelier_block".into(),
            height_mm: 12.0,
            letter_spacing_mm: 1.5,
            envelope: TextEnvelope::Straight,
            origin: Point::new(0.0, 0.0),
            rotation_deg: 0.0,
            stitch_mode: TextStitchMode::Satin,
        },
        StitchParams::satin_default(),
    ));
    doc.objects.push(make_obj(
        "star",
        "t_crimson",
        ObjectGeometry::Motif {
            motif_id: "star_8".into(),
            origin: Point::new(0.0, -30.0),
            scale: 0.8,
            rotation_deg: 0.0,
        },
        StitchParams::run_default(),
    ));

    apply_fabric_preset(&mut doc, FabricType::BlackPique);
    assert_eq!(doc.fabric, FabricType::BlackPique);
    assert!((doc.objects[0].params.pull_comp_mm - 0.35).abs() < 1e-6);
    assert!(
        doc.objects[0]
            .params
            .underlay
            .contains(&UnderlayKind::DoubleZigZag)
    );

    let compiler = DefaultStitchCompiler;
    let opt = compiler.optimize_sequence(&doc);
    let plan = compiler.compile_document(&opt).unwrap();
    assert!(plan.metrics.total_stitches > 500);
    assert_eq!(plan.color_stops.len(), 3);
    let tiles = compiler
        .split_multi_hoop(&plan, &HoopSpec::hoop_100x100(), 12.0)
        .unwrap();
    assert_eq!(tiles.len(), 1);
}

// =============================================================================
// 10. Performance Benchmark (< 80 ms on a 15,000+ stitch design)
// =============================================================================

#[test]
fn performance_15k_stitch_design_under_80ms() {
    let mut doc = TambourDocument::new("perf-15k", "Performance Benchmark 15k");
    doc.hoop = HoopSpec::hoop_200x200();

    // Build a realistic multi-layer ~16k-stitch crest:
    // 1. Large 110×90 mm tatami background with a 24 mm center hole (~8,000+ stitches)
    let mut bg_p = StitchParams::fill_default(15.0);
    bg_p.density_mm = 0.40;
    bg_p.stitch_length_mm = 3.2;
    bg_p.underlay = vec![UnderlayKind::EdgeRun, UnderlayKind::Tatami];
    doc.objects.push(make_obj(
        "bg",
        "t_navy",
        ObjectGeometry::Fill {
            outer: BezierPath::rect(Point::new(0.0, 0.0), 110.0, 90.0),
            holes: vec![BezierPath::circle(Point::new(0.0, 0.0), 12.0)],
            pattern: FillPattern::TatamiStandard,
        },
        bg_p,
    ));

    // 2. Second layered 90×65 mm tatami crest fill (~5,500+ stitches)
    let mut mid_p = StitchParams::fill_default(-30.0);
    mid_p.density_mm = 0.40;
    mid_p.stitch_length_mm = 3.2;
    mid_p.underlay = vec![UnderlayKind::EdgeRun];
    doc.objects.push(make_obj(
        "mid",
        "t_crimson",
        ObjectGeometry::Fill {
            outer: BezierPath::ellipse(Point::new(0.0, 0.0), 46.0, 36.0),
            holes: Vec::new(),
            pattern: FillPattern::TatamiBrick,
        },
        mid_p,
    ));

    // 3. Wave snowdrift accent fill (~1,500+ stitches)
    let mut wave_p = StitchParams::fill_default(0.0);
    wave_p.density_mm = 0.42;
    wave_p.stitch_length_mm = 3.0;
    wave_p.underlay.clear();
    doc.objects.push(make_obj(
        "snow",
        "t_ivory",
        ObjectGeometry::Fill {
            outer: BezierPath::rect(Point::new(0.0, 18.0), 60.0, 22.0),
            holes: Vec::new(),
            pattern: FillPattern::Wave,
        },
        wave_p,
    ));

    // 4. Merrowed gold satin border ring around the whole patch (~1,200+ stitches)
    let mut border_p = StitchParams::satin_default();
    border_p.density_mm = 0.38;
    border_p.underlay = vec![UnderlayKind::CenterRun, UnderlayKind::ZigZag];
    doc.objects.push(make_obj(
        "border",
        "t_gold",
        ObjectGeometry::Run {
            path: BezierPath::rect(Point::new(0.0, 0.0), 112.0, 92.0),
            style: RunStyle::SatinBorder,
            width_mm: 3.8,
        },
        border_p,
    ));

    // Warm-up once to avoid first-allocation cold noise, then time compilation.
    let start = Instant::now();
    let plan = compile_document(&doc).unwrap();
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;

    assert!(
        plan.metrics.total_stitches >= 15_000,
        "benchmark design must have >= 15,000 stitches (got {})",
        plan.metrics.total_stitches
    );
    assert!(
        elapsed_ms < 80.0,
        "15k+ stitch compilation took {elapsed_ms:.2} ms (budget < 80 ms) for {} stitches",
        plan.metrics.total_stitches
    );
}

// =============================================================================
// 11. Adversarial Geometry, Multi-Hole, Concave U-Shape, Round Hoop & Edge Cases
// =============================================================================

#[test]
fn fill_multiple_holes_all_seven_patterns_and_rotated_angles() {
    // 60×36 mm rectangle with TWO circular holes side by side (like a figure-8 / mask).
    let outer = BezierPath::rect(Point::new(0.0, 0.0), 60.0, 36.0);
    let h1 = BezierPath::circle(Point::new(-12.0, 0.0), 6.0);
    let h2 = BezierPath::circle(Point::new(12.0, 0.0), 6.0);
    let r1 = tambour_engine::poly::clean_ring(&h1.flatten(0.05)[0]);
    let r2 = tambour_engine::poly::clean_ring(&h2.flatten(0.05)[0]);

    let patterns = [
        FillPattern::TatamiStandard,
        FillPattern::TatamiBrick,
        FillPattern::Wave,
        FillPattern::Contour,
        FillPattern::Ripple,
        FillPattern::CrossStitch,
        FillPattern::Stipple,
    ];

    for (idx, pattern) in patterns.into_iter().enumerate() {
        let mut p = StitchParams::fill_default((idx as f64) * 25.0);
        p.density_mm = 0.55;
        p.underlay = vec![UnderlayKind::EdgeRun, UnderlayKind::Tatami];

        let mut doc = TambourDocument::new("multi_hole", "Two-Hole Fill");
        doc.objects.push(make_obj(
            "two_hole",
            "t_slate",
            ObjectGeometry::Fill {
                outer: outer.clone(),
                holes: vec![h1.clone(), h2.clone()],
                pattern,
            },
            p,
        ));

        let plan = compile_document(&doc).unwrap();
        assert!(plan.metrics.total_stitches >= 80);

        for pt in normal_points(&plan) {
            assert!(
                !point_in_ring(pt, &r1) && !point_in_ring(pt, &r2),
                "pattern {pattern:?} put stitch {pt:?} inside one of two holes!"
            );
        }
        for (a, b) in normal_segments(&plan) {
            assert!(
                !segment_crosses_hole(a, b, &r1) && !segment_crosses_hole(a, b, &r2),
                "pattern {pattern:?} crossed a hole with segment {a:?} -> {b:?}"
            );
        }
    }
}

#[test]
fn fill_concave_u_shape_routes_through_base_without_jumping_notch() {
    // U-shape: outer 40×40 mm with a deep 16×26 mm open top notch centered at x = 0, y in [-6, 20].
    let u_pts = [
        Point::new(-20.0, -20.0),
        Point::new(20.0, -20.0),
        Point::new(20.0, 20.0),
        Point::new(8.0, 20.0),
        Point::new(8.0, -6.0),
        Point::new(-8.0, -6.0),
        Point::new(-8.0, 20.0),
        Point::new(-20.0, 20.0),
    ];
    let outer = BezierPath::from_polyline(&u_pts, true);
    let mut p = StitchParams::fill_default(0.0);
    p.underlay.clear();
    p.density_mm = 0.55;

    let mut doc = TambourDocument::new("ushape", "Concave U");
    doc.objects.push(make_obj(
        "u",
        "t_navy",
        ObjectGeometry::Fill {
            outer,
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        p,
    ));

    let plan = compile_document(&doc).unwrap();
    // Should connect both arms via the bottom base with ONLY the single initial entry jump!
    assert_eq!(plan.metrics.jump_count, 1);

    // Zero normal stitch segments may cross the open notch interior (x in (-7.5, 7.5), y > -5.5)!
    for (a, b) in normal_segments(&plan) {
        let mid = a.lerp(b, 0.5);
        assert!(
            !(mid.x.abs() < 7.0 && mid.y > -5.0),
            "segment {a:?} -> {b:?} bridged across the open concave U-notch!"
        );
    }
}

#[test]
fn fill_disjoint_compound_islands_emit_clean_trim_and_jump() {
    // Compound BezierPath containing two completely disjoint rectangles 24 mm apart.
    let mut compound = BezierPath::new(true);
    let push_rect = |path: &mut BezierPath, cx: f64| {
        path.segments.push(PathSegment::MoveTo {
            to: Point::new(cx - 8.0, -8.0),
        });
        path.segments.push(PathSegment::LineTo {
            to: Point::new(cx + 8.0, -8.0),
        });
        path.segments.push(PathSegment::LineTo {
            to: Point::new(cx + 8.0, 8.0),
        });
        path.segments.push(PathSegment::LineTo {
            to: Point::new(cx - 8.0, 8.0),
        });
        path.segments.push(PathSegment::Close);
    };
    push_rect(&mut compound, -20.0);
    push_rect(&mut compound, 20.0);

    let mut p = StitchParams::fill_default(0.0);
    p.underlay.clear();

    let mut doc = TambourDocument::new("disjoint", "Two Disjoint Islands");
    doc.objects.push(make_obj(
        "islands",
        "t_forest",
        ObjectGeometry::Fill {
            outer: compound,
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        p,
    ));

    let plan = compile_document(&doc).unwrap();
    // Must emit a jump + trim between the two islands (2 jumps total: initial + bridge),
    // and ZERO normal stitch segments crossing x = 0!
    assert_eq!(plan.metrics.jump_count, 2);
    assert!(plan.metrics.trim_count >= 1);
    for (a, b) in normal_segments(&plan) {
        assert!(
            a.x.signum() == b.x.signum(),
            "normal stitch {a:?} -> {b:?} dragged across open gap between disjoint islands!"
        );
    }
}

#[test]
fn satin_curved_cubic_bezier_with_multiple_rungs() {
    // Curved S-ribbon defined with genuine PathSegment::CubicTo Bézier curves + 2 rungs.
    let left = BezierPath {
        segments: vec![
            PathSegment::MoveTo {
                to: Point::new(-25.0, 3.0),
            },
            PathSegment::CubicTo {
                ctrl1: Point::new(-8.0, 14.0),
                ctrl2: Point::new(8.0, -8.0),
                to: Point::new(25.0, 3.0),
            },
        ],
        closed: false,
    };
    let right = BezierPath {
        segments: vec![
            PathSegment::MoveTo {
                to: Point::new(-25.0, -3.0),
            },
            PathSegment::CubicTo {
                ctrl1: Point::new(-8.0, 8.0),
                ctrl2: Point::new(8.0, -14.0),
                to: Point::new(25.0, -3.0),
            },
        ],
        closed: false,
    };
    let rail = SatinRail {
        left,
        right,
        rungs: vec![
            SatinRung {
                left: Point::new(-10.0, 7.0),
                right: Point::new(-10.0, 1.0),
            },
            SatinRung {
                left: Point::new(10.0, -1.0),
                right: Point::new(10.0, -7.0),
            },
        ],
    };

    let mut doc = TambourDocument::new("cubic_satin", "Curved S-Satin");
    doc.objects.push(make_obj(
        "s_curve",
        "t_gold",
        ObjectGeometry::Satin { rail },
        StitchParams::satin_default(),
    ));

    let plan = compile_document(&doc).unwrap();
    assert!(plan.metrics.total_stitches >= 140);
    assert!(plan.metrics.width_mm > 48.0);
    assert!(!plan.warnings.iter().any(|w| w.code == "LONG_STITCHES"));
}

#[test]
fn density_round_hoop_corner_overflow_detection() {
    // 116×116 mm square fits width/height of 150 mm Round Tambour, but corners sit at r = 82 mm > 75 mm!
    let mut doc = TambourDocument::new("round_ovf", "Round Hoop Overflow");
    doc.hoop = HoopSpec::hoop_150_round();
    doc.objects.push(make_obj(
        "big_sq",
        "t_navy",
        ObjectGeometry::Run {
            path: BezierPath::rect(Point::new(0.0, 0.0), 116.0, 116.0),
            style: RunStyle::Single,
            width_mm: 1.0,
        },
        StitchParams::run_default(),
    ));

    let plan = compile_document(&doc).unwrap();
    assert!(
        plan.metrics.exceeds_hoop,
        "116×116 mm square corners exceed 150 mm round hoop radius (75 mm)"
    );
    assert!(plan.warnings.iter().any(|w| w.code == "HOOP_OVERFLOW"));
}

#[test]
fn multihoop_2d_grid_horizontal_and_vertical_registration_marks() {
    // 260×240 mm design split into 130×130 mm hoops -> 2D grid (rows >= 2 AND cols >= 2).
    let mut doc = TambourDocument::new("grid_2d", "2D Multi-Hoop Grid");
    doc.hoop = HoopSpec::hoop_360x260();

    for &(cx, cy) in &[
        (-95.0, -85.0),
        (95.0, -85.0),
        (-95.0, 85.0),
        (95.0, 85.0),
        (0.0, 0.0),
    ] {
        let mut p = StitchParams::fill_default(0.0);
        p.density_mm = 0.8;
        p.underlay.clear();
        doc.objects.push(make_obj(
            &format!("blk_{cx}_{cy}"),
            "t_navy",
            ObjectGeometry::Fill {
                outer: BezierPath::rect(Point::new(cx, cy), 45.0, 45.0),
                holes: Vec::new(),
                pattern: FillPattern::TatamiStandard,
            },
            p,
        ));
    }

    let plan = compile_document(&doc).unwrap();
    let square_hoop = HoopSpec {
        id: "130x130".into(),
        name: "130 × 130 mm".into(),
        brand: "Test".into(),
        width_mm: 130.0,
        height_mm: 130.0,
        corner_radius_mm: 12.0,
        shape: HoopShape::RoundedRect,
    };

    let tiles = split_multi_hoop(&plan, &square_hoop, 14.0).unwrap();
    let max_row = tiles.iter().map(|t| t.row).max().unwrap_or(0);
    let max_col = tiles.iter().map(|t| t.col).max().unwrap_or(0);
    assert!(max_row >= 1 && max_col >= 1, "expected 2D grid of tiles");

    for tile in &tiles {
        assert!(!tile.plan.metrics.exceeds_hoop);
        assert!(tile.registration_marks.len() >= 2);
    }
}

#[test]
fn degenerate_empty_and_invisible_objects_never_panic() {
    // 1. Empty doc
    let empty_doc = TambourDocument::new("empty", "Empty");
    let empty_plan = compile_document(&empty_doc).unwrap();
    assert_eq!(empty_plan.metrics.total_stitches, 0);
    assert!(empty_plan.color_stops.is_empty());

    // 2. Invisible objects + degenerate zero-area geometries
    let mut doc = TambourDocument::new("degen", "Degenerate");
    let mut inv = make_obj(
        "invisible",
        "t_navy",
        ObjectGeometry::Fill {
            outer: BezierPath::rect(Point::new(0.0, 0.0), 20.0, 20.0),
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        StitchParams::fill_default(0.0),
    );
    inv.visible = false;
    doc.objects.push(inv);

    doc.objects.push(make_obj(
        "collinear",
        "t_gold",
        ObjectGeometry::Fill {
            outer: BezierPath::from_polyline(
                &[
                    Point::new(0.0, 0.0),
                    Point::new(5.0, 0.0),
                    Point::new(10.0, 0.0),
                ],
                true,
            ),
            holes: Vec::new(),
            pattern: FillPattern::Stipple,
        },
        StitchParams::fill_default(0.0),
    ));

    doc.objects.push(make_obj(
        "empty_satin",
        "t_crimson",
        ObjectGeometry::Satin {
            rail: SatinRail::default(),
        },
        StitchParams::satin_default(),
    ));

    doc.objects.push(make_obj(
        "raw",
        "t_ivory",
        ObjectGeometry::RawStitches {
            points: vec![
                Point::new(0.0, 0.0),
                Point::new(3.0, 0.0),
                Point::new(6.0, 0.0),
            ],
        },
        StitchParams::run_default(),
    ));

    let plan = compile_document(&doc).unwrap();
    assert_eq!(plan.metrics.total_stitches, 3);
    assert_eq!(plan.color_stops.len(), 1);
}

#[test]
fn showcase_espresso_cup_compiles_cleanly_within_free_tier() {
    let doc = tambour_lettering::showcase_document("espresso-cup")
        .expect("espresso-cup showcase should exist");
    let plan = compile_document(&doc).unwrap();

    assert!(plan.metrics.total_stitches > 400);
    assert!(!plan.metrics.exceeds_hoop);
    assert!(!plan.metrics.exceeds_free_tier);
    assert_eq!(plan.color_stops.len(), 2);
    assert!(
        !plan
            .warnings
            .iter()
            .any(|w| w.severity == WarningSeverity::Danger),
        "starter showcase should have zero Danger warnings: {:?}",
        plan.warnings
    );
}
