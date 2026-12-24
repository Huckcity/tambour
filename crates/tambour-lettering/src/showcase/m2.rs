//! Handcrafted Showcase Projects #10 through #18 (M1/M2 advanced textile & commercial pieces).

use std::f64::consts::PI;

use tambour_model::*;

use super::base_doc;
use crate::geom_util::*;

// ===========================================================================
// 10. SASHIKO ASANOHA (130×180 mm, IndigoDenim — pure TripleBean quilt block)
// ===========================================================================

pub(crate) fn sashiko_asanoha() -> TambourDocument {
    let mut doc = base_doc(
        "sashiko-asanoha",
        "Sashiko Asanoha Block",
        "Authentic Japanese Asanoha hemp-leaf lattice stitched purely in warm-ivory TripleBean running stitch with zero tatami fills.",
        HoopSpec::hoop_130x180(),
        FabricType::IndigoDenim,
    );

    let mut sashiko_p = StitchParams::run_default();
    sashiko_p.stitch_length_mm = 3.2;

    // Equilateral triangle grid of side `a = 24 mm`, tiled cleanly across 4×6 cells (~96×125 mm)
    let a = 24.0;
    let h = a * 3.0_f64.sqrt() * 0.5; // ~20.78 mm
    let cols = 4usize;
    let rows = 6usize;
    let half_w = (cols as f64) * a * 0.5;
    let half_h = (rows as f64) * h * 0.5;
    let y_shift = 6.0; // Lift lattice slightly so bottom ASANOHA caption centers the whole block

    let mut seg_idx = 0usize;
    let mut push_seg = |doc: &mut TambourDocument, p0: Point, p1: Point, name: &str| {
        doc.objects.push(run_obj(
            format!("asanoha_{seg_idx}"),
            name,
            "t_ivory",
            BezierPath::from_polyline(
                &[
                    Point::new(p0.x, p0.y + y_shift),
                    Point::new(p1.x, p1.y + y_shift),
                ],
                false,
            ),
            RunStyle::TripleBean,
            0.9,
            sashiko_p.clone(),
        ));
        seg_idx += 1;
    };

    // Horizontal lattice rails
    for r in 0..=rows {
        let y = -half_h + (r as f64) * h;
        push_seg(
            &mut doc,
            Point::new(-half_w, y),
            Point::new(half_w, y),
            "Asanoha Horizontal Rail",
        );
    }

    // Equilateral triangles + internal centroid-to-vertex hemp-leaf spokes
    for r in 0..rows {
        let y0 = -half_h + (r as f64) * h;
        let y1 = y0 + h;
        let shift_top = if r % 2 == 0 { 0.5 * a } else { 0.0 };
        let shift_bot = if r % 2 == 0 { 0.0 } else { 0.5 * a };

        for c in 0..cols {
            let x_l = -half_w + (c as f64) * a;
            let x_r = x_l + a;

            if r % 2 == 0 {
                let p_bl = Point::new(x_l + shift_bot, y0);
                let p_br = Point::new(x_r + shift_bot, y0);
                let p_top = Point::new(x_l + shift_top, y1);
                // Upward triangle edges & Asanoha centroid spokes
                push_seg(&mut doc, p_bl, p_top, "Asanoha Up-Left Edge");
                push_seg(&mut doc, p_br, p_top, "Asanoha Up-Right Edge");
                let cent = Point::new(
                    (p_bl.x + p_br.x + p_top.x) / 3.0,
                    (p_bl.y + p_br.y + p_top.y) / 3.0,
                );
                push_seg(&mut doc, cent, p_bl, "Asanoha Hemp Spoke");
                push_seg(&mut doc, cent, p_br, "Asanoha Hemp Spoke");
                push_seg(&mut doc, cent, p_top, "Asanoha Hemp Spoke");
                // Downward triangle between this peak and next peak
                if c + 1 < cols {
                    let p_top_r = Point::new(x_r + shift_top, y1);
                    let cent_d = Point::new(
                        (p_br.x + p_top.x + p_top_r.x) / 3.0,
                        (p_br.y + p_top.y + p_top_r.y) / 3.0,
                    );
                    push_seg(&mut doc, cent_d, p_br, "Asanoha Hemp Spoke");
                    push_seg(&mut doc, cent_d, p_top, "Asanoha Hemp Spoke");
                    push_seg(&mut doc, cent_d, p_top_r, "Asanoha Hemp Spoke");
                }
            } else {
                let p_tl = Point::new(x_l + shift_top, y1);
                let p_tr = Point::new(x_r + shift_top, y1);
                let p_bot = Point::new(x_l + shift_bot, y0);
                push_seg(&mut doc, p_tl, p_bot, "Asanoha Down-Left Edge");
                push_seg(&mut doc, p_tr, p_bot, "Asanoha Down-Right Edge");
                let cent = Point::new(
                    (p_tl.x + p_tr.x + p_bot.x) / 3.0,
                    (p_tl.y + p_tr.y + p_bot.y) / 3.0,
                );
                push_seg(&mut doc, cent, p_tl, "Asanoha Hemp Spoke");
                push_seg(&mut doc, cent, p_tr, "Asanoha Hemp Spoke");
                push_seg(&mut doc, cent, p_bot, "Asanoha Hemp Spoke");
                if c + 1 < cols {
                    let p_bot_r = Point::new(x_r + shift_bot, y0);
                    let cent_u = Point::new(
                        (p_tr.x + p_bot.x + p_bot_r.x) / 3.0,
                        (p_tr.y + p_bot.y + p_bot_r.y) / 3.0,
                    );
                    push_seg(&mut doc, cent_u, p_tr, "Asanoha Hemp Spoke");
                    push_seg(&mut doc, cent_u, p_bot, "Asanoha Hemp Spoke");
                    push_seg(&mut doc, cent_u, p_bot_r, "Asanoha Hemp Spoke");
                }
            }
        }
    }

    // Crisp double quilt block border frame + Sashiko Geometric title caption below
    doc.objects.push(run_obj(
        "sashiko_frame_inner",
        "Ivory Quilt Block Frame",
        "t_ivory",
        BezierPath::rect(
            Point::new(0.0, y_shift),
            half_w * 2.0 + 4.0,
            half_h * 2.0 + 4.0,
        ),
        RunStyle::TripleBean,
        1.0,
        sashiko_p.clone(),
    ));
    doc.objects.push(run_obj(
        "sashiko_frame_outer",
        "Slate Outer Basting Frame",
        "t_slate",
        BezierPath::rect(
            Point::new(0.0, y_shift),
            half_w * 2.0 + 12.0,
            half_h * 2.0 + 12.0,
        ),
        RunStyle::Single,
        0.6,
        sashiko_p,
    ));
    doc.objects.push(text_obj(
        "sashiko_title",
        "Sashiko Geometric ASANOHA Caption",
        "t_ivory",
        "ASANOHA",
        "sashiko_geo",
        8.5,
        2.2,
        TextEnvelope::Straight,
        Point::new(0.0, y_shift - (half_h + 14.0)),
        0.0,
        TextStitchMode::TripleBean,
        StitchParams::run_default(),
    ));

    doc
}

// ===========================================================================
// 11. AUTUMN MAPLE (100×100 mm, RawLinen — 5 split-angle tatami lobes + veins)
// ===========================================================================

pub(crate) fn autumn_maple() -> TambourDocument {
    let mut doc = base_doc(
        "autumn-maple",
        "Autumn Maple Leaf",
        "Five-lobed sculpted maple leaf with distinct TatamiStandard stitch angles (-65°, 65°, -35°, 35°, 0°) across ochre, vermilion, and crimson, crowned with espresso satin veins.",
        HoopSpec::hoop_100x100(),
        FabricType::RawLinen,
    );

    // 1. Lower-left lobe (Honey Ochre, -65°)
    let lobe_ll = BezierPath::from_polyline(
        &[
            Point::new(0.0, -12.0),
            Point::new(-12.0, -18.0),
            Point::new(-20.0, -15.5),
            Point::new(-28.5, -13.0),
            Point::new(-22.5, -6.5),
            Point::new(-15.0, -3.5),
            Point::new(-3.0, -7.5),
        ],
        true,
    );
    doc.objects.push(fill_obj(
        "lobe_lower_left",
        "Lower-Left Lobe (-65°)",
        "t_ochre",
        lobe_ll,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(-65.0),
    ));

    // 2. Lower-right lobe (Honey Ochre, +65°)
    let lobe_lr = BezierPath::from_polyline(
        &[
            Point::new(0.0, -12.0),
            Point::new(12.0, -18.0),
            Point::new(20.0, -15.5),
            Point::new(28.5, -13.0),
            Point::new(22.5, -6.5),
            Point::new(15.0, -3.5),
            Point::new(3.0, -7.5),
        ],
        true,
    );
    doc.objects.push(fill_obj(
        "lobe_lower_right",
        "Lower-Right Lobe (+65°)",
        "t_ochre",
        lobe_lr,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(65.0),
    ));

    // 3. Mid-left lobe (Koi Vermilion, -35°)
    let lobe_ml = BezierPath::from_polyline(
        &[
            Point::new(-2.0, -9.0),
            Point::new(-18.5, -4.5),
            Point::new(-33.5, 2.5),
            Point::new(-27.0, 9.0),
            Point::new(-36.5, 16.5),
            Point::new(-24.0, 17.8),
            Point::new(-19.5, 23.0),
            Point::new(-10.5, 11.5),
            Point::new(-1.0, 0.5),
        ],
        true,
    );
    doc.objects.push(fill_obj(
        "lobe_mid_left",
        "Mid-Left Lobe (-35°)",
        "t_coral",
        lobe_ml,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(-35.0),
    ));

    // 4. Mid-right lobe (Koi Vermilion, +35°)
    let lobe_mr = BezierPath::from_polyline(
        &[
            Point::new(2.0, -9.0),
            Point::new(18.5, -4.5),
            Point::new(33.5, 2.5),
            Point::new(27.0, 9.0),
            Point::new(36.5, 16.5),
            Point::new(24.0, 17.8),
            Point::new(19.5, 23.0),
            Point::new(10.5, 11.5),
            Point::new(1.0, 0.5),
        ],
        true,
    );
    doc.objects.push(fill_obj(
        "lobe_mid_right",
        "Mid-Right Lobe (+35°)",
        "t_coral",
        lobe_mr,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(35.0),
    ));

    // 5. Tall central apical lobe (Atelier Crimson, 0° crisp horizontal sheen contrast!)
    let lobe_center = BezierPath::from_polyline(
        &[
            Point::new(0.0, -10.0),
            Point::new(-10.5, 10.5),
            Point::new(-15.5, 21.5),
            Point::new(-8.2, 22.0),
            Point::new(-9.5, 31.5),
            Point::new(-4.2, 29.0),
            Point::new(0.0, 39.5),
            Point::new(4.2, 29.0),
            Point::new(9.5, 31.5),
            Point::new(8.2, 22.0),
            Point::new(15.5, 21.5),
            Point::new(10.5, 10.5),
        ],
        true,
    );
    doc.objects.push(fill_obj(
        "lobe_center",
        "Central Apical Lobe (0°)",
        "t_crimson",
        lobe_center,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(0.0),
    ));

    // 6. Dark Espresso curved petiole stem + 5 radiating primary satin veins + fine branch veins
    let stem = sample_quad(
        Point::new(-5.5, -39.5),
        Point::new(-1.5, -24.0),
        Point::new(0.0, -10.5),
        12,
    );
    let stem_w: Vec<f64> = (0..stem.len())
        .map(|i| {
            let t = i as f64 / (stem.len() - 1) as f64;
            2.0 + 1.4 * t
        })
        .collect();
    doc.objects.push(satin_obj(
        "maple_stem",
        "Espresso Petiole Stem",
        "t_espresso",
        tapered_satin_rail(&stem, &stem_w, true),
        StitchParams::satin_default(),
    ));

    let primary_veins = [
        (Point::new(0.0, -10.5), Point::new(0.0, 34.0), 2.4),
        (Point::new(0.0, -10.5), Point::new(-31.0, 14.0), 2.1),
        (Point::new(0.0, -10.5), Point::new(31.0, 14.0), 2.1),
        (Point::new(0.0, -11.0), Point::new(-24.0, -12.5), 1.8),
        (Point::new(0.0, -11.0), Point::new(24.0, -12.5), 1.8),
    ];
    for (idx, &(b, t, w0)) in primary_veins.iter().enumerate() {
        doc.objects.push(satin_obj(
            format!("maple_vein_{idx}"),
            format!("Primary Maple Vein {}", idx + 1),
            "t_espresso",
            tapered_satin_rail(&[b, b.lerp(t, 0.5), t], &[w0, w0 * 0.65, 0.65], false),
            StitchParams::satin_default(),
        ));
    }
    let secondary_veins = [
        (Point::new(0.0, 10.0), Point::new(-11.0, 20.5)),
        (Point::new(0.0, 10.0), Point::new(11.0, 20.5)),
        (Point::new(0.0, 21.0), Point::new(-7.5, 29.0)),
        (Point::new(0.0, 21.0), Point::new(7.5, 29.0)),
        (Point::new(-15.0, 1.5), Point::new(-28.0, 3.0)),
        (Point::new(15.0, 1.5), Point::new(28.0, 3.0)),
        (Point::new(-15.0, 1.5), Point::new(-19.0, 17.5)),
        (Point::new(15.0, 1.5), Point::new(19.0, 17.5)),
    ];
    for (idx, &(a, b)) in secondary_veins.iter().enumerate() {
        doc.objects.push(run_obj(
            format!("maple_subvein_{idx}"),
            "Branching Vein",
            "t_espresso",
            BezierPath::from_polyline(&[a, b], false),
            RunStyle::TripleBean,
            0.7,
            StitchParams::run_default(),
        ));
    }

    doc
}

// ===========================================================================
// 12. NAUTICAL ANCHOR (100×100 mm, IndigoDenim — anchor, twisted rope, Micro Run)
// ===========================================================================

pub(crate) fn nautical_anchor() -> TambourDocument {
    let mut doc = base_doc(
        "nautical-anchor",
        "North Sea Maritime Anchor",
        "Classic ivory maritime anchor wrapped in S-curved twisted brass-and-crimson rope satin, anchored by a crisp 5.5 mm Micro Run 'NORTH SEA' caption.",
        HoopSpec::hoop_100x100(),
        FabricType::IndigoDenim,
    );

    // 1. Back rope loops (stitched UNDER anchor shank for true 3D wrapped depth!)
    let rope_back_1 = sample_quad(
        Point::new(-5.0, 28.0),
        Point::new(-15.5, 22.0),
        Point::new(-9.0, 12.0),
        12,
    );
    let rope_back_2 = sample_quad(
        Point::new(10.5, 4.0),
        Point::new(18.0, -5.0),
        Point::new(7.0, -14.0),
        12,
    );
    doc.objects.push(satin_obj(
        "rope_under_1",
        "Rope Back Loop Upper",
        "t_gold",
        smooth_satin_rail(&rope_back_1, 3.0),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "rope_under_2",
        "Rope Back Loop Lower",
        "t_gold",
        smooth_satin_rail(&rope_back_2, 3.0),
        StitchParams::satin_default(),
    ));

    // 2. Warm Ivory maritime anchor (shackle ring, stock crossbar, tapered shank, curved arms, flukes)
    doc.objects.push(satin_obj(
        "anchor_ring",
        "Anchor Shackle Ring",
        "t_ivory",
        satin_ring(Point::new(0.0, 32.5), 5.6, 2.3, 28),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "anchor_stock",
        "Anchor Crossbar Stock",
        "t_ivory",
        smooth_satin_rail(&[Point::new(-17.5, 20.0), Point::new(17.5, 20.0)], 3.4),
        StitchParams::satin_default(),
    ));
    for (tag, sx) in [("cap_l", -18.2), ("cap_r", 18.2)] {
        doc.objects.push(satin_obj(
            tag,
            "Stock End Cap",
            "t_ivory",
            satin_ring(Point::new(sx, 20.0), 1.6, 2.4, 14),
            StitchParams::satin_default(),
        ));
    }
    doc.objects.push(satin_obj(
        "anchor_shank",
        "Tapered Anchor Shank",
        "t_ivory",
        tapered_satin_rail(
            &[
                Point::new(0.0, 27.5),
                Point::new(0.0, 5.0),
                Point::new(0.0, -17.5),
            ],
            &[3.3, 4.4, 5.6],
            true,
        ),
        StitchParams::satin_default(),
    ));

    // Grand sweeping U-curved anchor arms peaking smoothly at the crown
    let arms = sample_cubic(
        Point::new(-24.5, -2.5),
        Point::new(-18.5, -22.5),
        Point::new(18.5, -22.5),
        Point::new(24.5, -2.5),
        24,
    );
    let arm_w: Vec<f64> = (0..arms.len())
        .map(|i| {
            let t = i as f64 / (arms.len() - 1) as f64;
            3.0 + 2.4 * (PI * t).sin()
        })
        .collect();
    doc.objects.push(satin_obj(
        "anchor_arms",
        "Curved Anchor Arms",
        "t_ivory",
        tapered_satin_rail(&arms, &arm_w, true),
        StitchParams::satin_default(),
    ));
    // Sharp spear-headed flukes
    doc.objects.push(satin_obj(
        "fluke_left",
        "Left Anchor Fluke",
        "t_ivory",
        diamond_ray_rail(
            Point::new(-22.5, -5.5),
            Point::new(-28.5, 4.0),
            3.0,
            6.2,
            0.35,
        ),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "fluke_right",
        "Right Anchor Fluke",
        "t_ivory",
        diamond_ray_rail(
            Point::new(22.5, -5.5),
            Point::new(28.5, 4.0),
            3.0,
            6.2,
            0.35,
        ),
        StitchParams::satin_default(),
    ));

    // 3. Front twisted brass-and-crimson maritime rope segments crossing OVER the shank
    let rope_over_1 = sample_quad(
        Point::new(-9.0, 12.0),
        Point::new(0.5, 8.5),
        Point::new(10.5, 4.0),
        12,
    );
    let rope_over_2 = sample_cubic(
        Point::new(7.0, -14.0),
        Point::new(-6.0, -19.0),
        Point::new(12.0, -25.5),
        Point::new(26.5, -21.0),
        16,
    );
    doc.objects.push(satin_obj(
        "rope_over_1",
        "Rope Over-Wrap Upper",
        "t_gold",
        smooth_satin_rail(&rope_over_1, 3.2),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "rope_over_2",
        "Rope Trailing Tail",
        "t_gold",
        smooth_satin_rail(&rope_over_2, 3.0),
        StitchParams::satin_default(),
    ));
    // Crimson twisted lay stripe along rope
    doc.objects.push(run_obj(
        "rope_lay_1",
        "Crimson Rope Twist Accent",
        "t_crimson",
        BezierPath::from_polyline(&rope_over_1, false),
        RunStyle::TripleBean,
        0.9,
        StitchParams::run_default(),
    ));
    doc.objects.push(run_obj(
        "rope_lay_2",
        "Crimson Rope Tail Accent",
        "t_crimson",
        BezierPath::from_polyline(&rope_over_2, false),
        RunStyle::TripleBean,
        0.9,
        StitchParams::run_default(),
    ));

    // 4. Tiny 5.5 mm Micro Run "NORTH SEA" maritime caption below anchor
    doc.objects.push(satin_obj(
        "caption_dash_l",
        "Caption Left Dash",
        "t_gold",
        smooth_satin_rail(&[Point::new(-33.0, -34.5), Point::new(-25.5, -34.5)], 1.5),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "caption_dash_r",
        "Caption Right Dash",
        "t_gold",
        smooth_satin_rail(&[Point::new(25.5, -34.5), Point::new(33.0, -34.5)], 1.5),
        StitchParams::satin_default(),
    ));
    doc.objects.push(text_obj(
        "north_sea_caption",
        "Micro Run NORTH SEA",
        "t_ivory",
        "NORTH SEA",
        "micro_run",
        5.5,
        0.9,
        TextEnvelope::Straight,
        Point::new(0.0, -34.5),
        0.0,
        TextStitchMode::TripleBean,
        StitchParams::run_default(),
    ));

    doc
}

// ===========================================================================
// 13. CELTIC KNOT BORDER (160×260 mm, RawLinen — interwoven 3-strand satin braid)
// ===========================================================================

pub(crate) fn celtic_knot_border() -> TambourDocument {
    let mut doc = base_doc(
        "celtic-knot-border",
        "Emerald Celtic Braid Border",
        "Continuous 3-strand interwoven emerald and raw brass Celtic plait with true over-under satin crossings for cuff or table-linen trim.",
        HoopSpec::hoop_160x260(),
        FabricType::RawLinen,
    );

    // 1. Gold outer framing satin borders + inner hairline bead rails
    for (tag, x) in [("l", -34.0), ("r", 34.0)] {
        doc.objects.push(satin_obj(
            format!("rail_outer_{tag}"),
            "Brass Framing Satin Rail",
            "t_gold",
            smooth_satin_rail(&[Point::new(x, -104.0), Point::new(x, 104.0)], 3.0),
            StitchParams::satin_default(),
        ));
        let ix = x * 0.84;
        doc.objects.push(run_obj(
            format!("rail_bead_{tag}"),
            "Brass Inner Beading",
            "t_gold",
            BezierPath::from_polyline(&[Point::new(ix, -102.0), Point::new(ix, 102.0)], false),
            RunStyle::TripleBean,
            1.0,
            StitchParams::run_default(),
        ));
    }
    // Top & bottom satin end caps + Celtic triquetra finials
    for (tag, y) in [("top", 104.0), ("bot", -104.0)] {
        doc.objects.push(satin_obj(
            format!("cap_{tag}"),
            "Border End Cap",
            "t_gold",
            smooth_satin_rail(&[Point::new(-35.5, y), Point::new(35.5, y)], 3.0),
            StitchParams::satin_default(),
        ));
    }

    // 2. Three-strand continuous sinusoidal Celtic plait broken into clean OVER and UNDER passes!
    // Each strand k in 0..3 follows x(t) = A * sin(t + 2πk/3), y(t) linear from -94 to +94.
    let amp = 21.0;
    let cycles = 4.0;
    let total_theta = cycles * 2.0 * PI;
    let segs_per_cycle = 6usize; // 6 crossing intervals per full 2π wave
    let total_segs = (cycles as usize) * segs_per_cycle;
    let d_theta = total_theta / (total_segs as f64);

    let y_of = |theta: f64| -94.0 + 188.0 * (theta / total_theta);
    let strand_pt = |k: usize, theta: f64| {
        let phase = (k as f64) * 2.0 * PI / 3.0;
        Point::new(amp * (theta + phase).sin(), y_of(theta))
    };

    // Pass A: all UNDER segments (trimmed slightly at ends so zero double-satin collision occurs!)
    // Pass B: all OVER segments (full unbroken ribbons sweeping proudly over the crossing!)
    for pass_over in [false, true] {
        for k in 0..3 {
            let thread = if k == 1 { "t_gold" } else { "t_forest" };
            for s in 0..total_segs {
                let is_over = (s + k) % 2 == 0;
                if is_over != pass_over {
                    continue;
                }
                let trim = if is_over { 0.0 } else { 0.16 * d_theta };
                let t0 = (s as f64) * d_theta + trim;
                let t1 = ((s + 1) as f64) * d_theta - trim;
                let pts: Vec<Point> = (0..=8)
                    .map(|i| {
                        let t = t0 + (t1 - t0) * (i as f64 / 8.0);
                        strand_pt(k, t)
                    })
                    .collect();
                doc.objects.push(satin_obj(
                    format!("braid_k{k}_s{s}"),
                    format!("Celtic Strand {} Seg {}", k + 1, s + 1),
                    thread,
                    smooth_satin_rail(&pts, 4.2),
                    StitchParams::satin_default(),
                ));
            }
        }
    }

    // 3. Accent diamond knot bosses nestled inside each weave eye
    for i in 0..7 {
        let y = -78.0 + (i as f64) * 26.0;
        doc.objects.push(satin_obj(
            format!("knot_boss_{i}"),
            format!("Gold Weave Boss {}", i + 1),
            "t_ochre",
            diamond_ray_rail(
                Point::new(0.0, y - 3.2),
                Point::new(0.0, y + 3.2),
                0.7,
                3.2,
                0.5,
            ),
            StitchParams::satin_default(),
        ));
    }

    doc
}

// ===========================================================================
// 14. FOX WOODCUT (130×180 mm, DarkVelvet — multi-directional fur tatami fox)
// ===========================================================================

pub(crate) fn fox_woodcut() -> TambourDocument {
    let mut doc = base_doc(
        "fox-woodcut",
        "Woodland Red Fox",
        "Curled woodland red fox built from sculpted directional fur tatami panels in russet, coral, and warm ivory on midnight velvet, framed by stars and pine boughs.",
        HoopSpec::hoop_130x180(),
        FabricType::DarkVelvet,
    );

    // 1. Night-sky golden stars & crescent moon above the fox
    let crescent = sample_arc(Point::new(-32.0, 50.0), 8.5, 8.5, 0.45 * PI, 1.65 * PI, 16);
    let cres_w: Vec<f64> = (0..crescent.len())
        .map(|i| {
            let t = i as f64 / (crescent.len() - 1) as f64;
            0.8 + 2.8 * (PI * t).sin()
        })
        .collect();
    doc.objects.push(satin_obj(
        "woodland_moon",
        "Gold Crescent Moon",
        "t_gold",
        tapered_satin_rail(&crescent, &cres_w, true),
        StitchParams::satin_default(),
    ));
    for (idx, &(sx, sy, sc)) in [
        (32.0, 52.0, 0.65),
        (16.0, 58.0, 0.45),
        (-10.0, 57.0, 0.50),
        (42.0, 34.0, 0.42),
        (-42.0, 30.0, 0.42),
    ]
    .iter()
    .enumerate()
    {
        doc.objects.push(motif_obj(
            format!("fox_star_{idx}"),
            "Woodland Star",
            "t_gold",
            "star_5",
            Point::new(sx, sy),
            sc,
            0.0,
            StitchParams::satin_default(),
        ));
    }

    // 2. Woodland pine & fern base frame beneath fox
    doc.objects.push(motif_obj(
        "fox_fern_l",
        "Left Woodland Fern",
        "t_forest",
        "fern_frond",
        Point::new(-32.0, -48.0),
        0.95,
        62.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "fox_fern_r",
        "Right Woodland Fern",
        "t_forest",
        "fern_frond",
        Point::new(32.0, -48.0),
        0.95,
        -62.0,
        StitchParams::satin_default(),
    ));

    // 3. Curled Woodland Red Fox — multi-directional fur panels
    // Arched russet body back (angle = 25°)
    let body = smooth_closed_path(
        &[
            Point::new(-34.0, -18.0),
            Point::new(-38.0, 4.0),
            Point::new(-24.0, 26.0),
            Point::new(4.0, 28.0),
            Point::new(26.0, 14.0),
            Point::new(30.0, -12.0),
            Point::new(14.0, -24.0),
            Point::new(-18.0, -24.0),
        ],
        5,
    );
    doc.objects.push(fill_obj(
        "fox_body",
        "Fox Russet Back Fur (25°)",
        "t_russet",
        body,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(25.0),
    ));

    // Warm sunlit coral shoulder ruff (angle = 65°)
    let ruff = smooth_closed_path(
        &[
            Point::new(-18.0, 4.0),
            Point::new(-12.0, 22.0),
            Point::new(12.0, 22.0),
            Point::new(22.0, 6.0),
            Point::new(12.0, -8.0),
            Point::new(-10.0, -8.0),
        ],
        4,
    );
    doc.objects.push(fill_obj(
        "fox_ruff",
        "Fox Coral Shoulder Fur (65°)",
        "t_coral",
        ruff,
        Vec::new(),
        FillPattern::TatamiBrick,
        StitchParams::fill_default(65.0),
    ));

    // Sweeping bushy tail curling across the front (angle = -12°)
    let tail = smooth_closed_path(
        &[
            Point::new(-34.0, -16.0),
            Point::new(-28.0, -34.0),
            Point::new(-2.0, -39.0),
            Point::new(26.0, -34.0),
            Point::new(36.0, -20.0),
            Point::new(20.0, -16.0),
            Point::new(-4.0, -22.0),
            Point::new(-24.0, -16.0),
        ],
        5,
    );
    doc.objects.push(fill_obj(
        "fox_tail",
        "Fox Bushy Tail (-12°)",
        "t_coral",
        tail,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(-12.0),
    ));

    // Fluffy ivory tail tip (Wave fill!)
    let tail_tip = smooth_closed_path(
        &[
            Point::new(16.0, -32.0),
            Point::new(32.0, -31.0),
            Point::new(42.0, -19.0),
            Point::new(30.0, -14.0),
            Point::new(18.0, -19.0),
        ],
        4,
    );
    doc.objects.push(fill_obj(
        "fox_tail_tip",
        "Fluffy Ivory Tail Tip (Wave)",
        "t_ivory",
        tail_tip,
        Vec::new(),
        FillPattern::Wave,
        StitchParams::fill_default(20.0),
    ));

    // Pointed ears (coral base + dark espresso tips + ivory inner tufts)
    let ear_l = BezierPath::from_polyline(
        &[
            Point::new(-18.0, 26.0),
            Point::new(-22.0, 48.0),
            Point::new(-5.0, 34.0),
        ],
        true,
    );
    let ear_r = BezierPath::from_polyline(
        &[
            Point::new(18.0, 26.0),
            Point::new(22.0, 48.0),
            Point::new(5.0, 34.0),
        ],
        true,
    );
    doc.objects.push(fill_obj(
        "fox_ear_l",
        "Fox Left Ear",
        "t_coral",
        ear_l,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(75.0),
    ));
    doc.objects.push(fill_obj(
        "fox_ear_r",
        "Fox Right Ear",
        "t_coral",
        ear_r,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(105.0),
    ));

    // Sculpted triangular fox head (angle = 90°)
    let head = smooth_closed_path(
        &[
            Point::new(0.0, 36.0),
            Point::new(19.0, 28.0),
            Point::new(22.0, 14.0),
            Point::new(0.0, -2.0),
            Point::new(-22.0, 14.0),
            Point::new(-19.0, 28.0),
        ],
        4,
    );
    doc.objects.push(fill_obj(
        "fox_head",
        "Fox Sculpted Head (90°)",
        "t_coral",
        head,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(90.0),
    ));

    // Crisp ivory cheek ruffs & chest bib
    let cheek_l = BezierPath::from_polyline(
        &[
            Point::new(-22.0, 14.0),
            Point::new(-10.0, 15.0),
            Point::new(0.0, -2.0),
            Point::new(-14.0, 4.0),
        ],
        true,
    );
    let cheek_r = BezierPath::from_polyline(
        &[
            Point::new(22.0, 14.0),
            Point::new(10.0, 15.0),
            Point::new(0.0, -2.0),
            Point::new(14.0, 4.0),
        ],
        true,
    );
    let chest = BezierPath::from_polyline(
        &[
            Point::new(-11.0, 0.0),
            Point::new(11.0, 0.0),
            Point::new(7.0, -17.0),
            Point::new(0.0, -21.0),
            Point::new(-7.0, -17.0),
        ],
        true,
    );
    doc.objects.push(fill_obj(
        "fox_cheek_l",
        "Left Cream Cheek Ruff",
        "t_ivory",
        cheek_l,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(20.0),
    ));
    doc.objects.push(fill_obj(
        "fox_cheek_r",
        "Right Cream Cheek Ruff",
        "t_ivory",
        cheek_r,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(-20.0),
    ));
    doc.objects.push(fill_obj(
        "fox_chest",
        "Cream Chest Bib",
        "t_ivory",
        chest,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(85.0),
    ));
    // Inner ear tufts
    doc.objects.push(satin_obj(
        "ear_tuft_l",
        "Left Inner Ear Tuft",
        "t_ivory",
        petal_rail(Point::new(-12.5, 31.0), Point::new(-18.5, 42.0), 3.6, 0.4),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "ear_tuft_r",
        "Right Inner Ear Tuft",
        "t_ivory",
        petal_rail(Point::new(12.5, 31.0), Point::new(18.5, 42.0), 3.6, -0.4),
        StitchParams::satin_default(),
    ));

    // 4. Dark Espresso & Obsidian Black ear tips, snout nose, curved alert eyes, paws
    doc.objects.push(satin_obj(
        "ear_tip_l",
        "Dark Left Ear Tip",
        "t_espresso",
        diamond_ray_rail(
            Point::new(-19.5, 41.0),
            Point::new(-22.5, 49.0),
            4.6,
            3.2,
            0.25,
        ),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "ear_tip_r",
        "Dark Right Ear Tip",
        "t_espresso",
        diamond_ray_rail(
            Point::new(19.5, 41.0),
            Point::new(22.5, 49.0),
            4.6,
            3.2,
            0.25,
        ),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "fox_nose",
        "Shiny Black Fox Nose",
        "t_charcoal",
        diamond_ray_rail(Point::new(0.0, 2.2), Point::new(0.0, -3.2), 4.6, 3.4, 0.3),
        StitchParams::satin_default(),
    ));
    let eye_l = sample_quad(
        Point::new(-12.5, 16.5),
        Point::new(-8.5, 19.5),
        Point::new(-4.8, 16.0),
        8,
    );
    let eye_r = sample_quad(
        Point::new(4.8, 16.0),
        Point::new(8.5, 19.5),
        Point::new(12.5, 16.5),
        8,
    );
    doc.objects.push(satin_obj(
        "fox_eye_l",
        "Fox Left Eye",
        "t_charcoal",
        smooth_satin_rail(&eye_l, 2.3),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "fox_eye_r",
        "Fox Right Eye",
        "t_charcoal",
        smooth_satin_rail(&eye_r, 2.3),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "fox_paw_l",
        "Tucked Front Paw Left",
        "t_espresso",
        petal_rail(Point::new(-12.0, -21.0), Point::new(-5.5, -26.5), 4.4, 0.4),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "fox_paw_r",
        "Tucked Front Paw Right",
        "t_espresso",
        petal_rail(Point::new(12.0, -21.0), Point::new(5.5, -26.5), 4.4, -0.4),
        StitchParams::satin_default(),
    ));

    doc
}

// ===========================================================================
// 15. VINTAGE BICYCLE (130×180 mm, CreamFelt — spoked wheels + flower basket)
// ===========================================================================

pub(crate) fn vintage_bicycle() -> TambourDocument {
    let mut doc = base_doc(
        "vintage-bicycle",
        "French Town Bicycle",
        "Fine-line French step-through bicycle with spoked wheels in TripleBean, slim brass satin frame, woven wicker basket overflowing with wildflowers, and script banner.",
        HoopSpec::hoop_130x180(),
        FabricType::CreamFelt,
    );

    let rear_hub = Point::new(-31.0, -14.0);
    let front_hub = Point::new(31.0, -14.0);
    let wheel_r = 19.5;

    // 1. Storm Slate radial wheel spokes & inner rims (12 crisp spokes per wheel)
    for (tag, hub) in [("rear", rear_hub), ("front", front_hub)] {
        doc.objects.push(run_obj(
            format!("rim_inner_{tag}"),
            "Silver Wheel Rim",
            "t_slate",
            BezierPath::circle(hub, wheel_r - 2.2),
            RunStyle::Single,
            0.6,
            StitchParams::run_default(),
        ));
        for i in 0..12 {
            let a = (i as f64) * PI / 6.0;
            doc.objects.push(run_obj(
                format!("spoke_{tag}_{i}"),
                "Wheel Spoke",
                "t_slate",
                BezierPath::from_polyline(
                    &[
                        hub,
                        Point::new(
                            hub.x + (wheel_r - 2.2) * a.cos(),
                            hub.y + (wheel_r - 2.2) * a.sin(),
                        ),
                    ],
                    false,
                ),
                RunStyle::Single,
                0.5,
                StitchParams::run_default(),
            ));
        }
    }

    // 2. Obsidian Black tires, chainring, chain & curved mudguard fenders
    for (tag, hub) in [("rear", rear_hub), ("front", front_hub)] {
        doc.objects.push(satin_obj(
            format!("tire_{tag}"),
            format!("Rubber Tire ({tag})"),
            "t_charcoal",
            satin_ring(hub, wheel_r, 2.2, 44),
            StitchParams::satin_default(),
        ));
        doc.objects.push(satin_obj(
            format!("hub_{tag}"),
            "Wheel Hub",
            "t_charcoal",
            satin_ring(hub, 1.8, 1.8, 14),
            StitchParams::satin_default(),
        ));
    }
    let rear_fender = sample_arc(
        rear_hub,
        wheel_r + 2.8,
        wheel_r + 2.8,
        0.15 * PI,
        0.92 * PI,
        18,
    );
    let front_fender = sample_arc(
        front_hub,
        wheel_r + 2.8,
        wheel_r + 2.8,
        0.12 * PI,
        0.85 * PI,
        18,
    );
    doc.objects.push(run_obj(
        "fender_rear",
        "Rear Fender Arc",
        "t_charcoal",
        BezierPath::from_polyline(&rear_fender, false),
        RunStyle::TripleBean,
        1.0,
        StitchParams::run_default(),
    ));
    doc.objects.push(run_obj(
        "fender_front",
        "Front Fender Arc",
        "t_charcoal",
        BezierPath::from_polyline(&front_fender, false),
        RunStyle::TripleBean,
        1.0,
        StitchParams::run_default(),
    ));
    let bb = Point::new(-4.0, -14.5);
    doc.objects.push(run_obj(
        "chainring",
        "Crank Chainring",
        "t_charcoal",
        BezierPath::circle(bb, 5.2),
        RunStyle::TripleBean,
        0.9,
        StitchParams::run_default(),
    ));
    doc.objects.push(run_obj(
        "chain_top",
        "Drive Chain Top",
        "t_charcoal",
        BezierPath::from_polyline(&[Point::new(-31.0, -11.5), Point::new(-4.0, -9.5)], false),
        RunStyle::Single,
        0.6,
        StitchParams::run_default(),
    ));
    doc.objects.push(run_obj(
        "chain_bot",
        "Drive Chain Bottom",
        "t_charcoal",
        BezierPath::from_polyline(&[Point::new(-31.0, -16.8), Point::new(-4.0, -19.5)], false),
        RunStyle::Single,
        0.6,
        StitchParams::run_default(),
    ));

    // 3. Raw Brass Gold slim satin French step-through town frame & handlebars
    let seat_top = Point::new(-15.5, 16.0);
    let head_top = Point::new(19.5, 18.0);
    let head_bot = Point::new(22.5, 6.0);
    let swan_upper = sample_cubic(
        Point::new(-12.5, 8.0),
        Point::new(-1.0, 3.0),
        Point::new(10.0, 7.0),
        Point::new(20.5, 15.0),
        14,
    );
    let swan_lower = sample_cubic(
        bb,
        Point::new(6.0, -10.0),
        Point::new(16.0, -2.0),
        head_bot,
        14,
    );
    let handlebars = sample_cubic(
        Point::new(19.5, 18.0),
        Point::new(18.0, 26.0),
        Point::new(11.0, 26.5),
        Point::new(6.5, 22.5),
        12,
    );
    let frame_parts: [(&str, Vec<Point>, f64); 7] = [
        (
            "rear_stay_top",
            vec![rear_hub, Point::new(-13.5, 11.0)],
            1.6,
        ),
        ("rear_stay_bot", vec![rear_hub, bb], 1.6),
        ("seat_tube", vec![bb, seat_top], 2.0),
        ("swan_upper", swan_upper, 1.8),
        ("swan_lower", swan_lower, 1.9),
        ("front_fork", vec![front_hub, head_bot, head_top], 2.0),
        ("handlebars", handlebars, 1.7),
    ];
    for (id, pts, w) in frame_parts {
        doc.objects.push(satin_obj(
            id,
            format!("Brass Bike Frame ({id})"),
            "t_gold",
            smooth_satin_rail(&pts, w),
            StitchParams::satin_default(),
        ));
    }

    // 4. Dark Espresso leather saddle, handlebar grip & woven wicker front basket
    let saddle = sample_quad(
        Point::new(-23.5, 17.5),
        Point::new(-15.5, 15.5),
        Point::new(-8.0, 17.0),
        10,
    );
    doc.objects.push(satin_obj(
        "bike_saddle",
        "Espresso Leather Saddle",
        "t_espresso",
        smooth_satin_rail(&saddle, 3.2),
        StitchParams::satin_default(),
    ));
    // Wicker front basket sitting at x = 23..43, y = 10..24
    let basket_box = [
        Point::new(23.5, 23.0),
        Point::new(43.5, 23.0),
        Point::new(40.5, 10.5),
        Point::new(24.5, 10.5),
    ];
    doc.objects.push(run_obj(
        "basket_rim",
        "Wicker Basket Frame",
        "t_espresso",
        BezierPath::from_polyline(&basket_box, true),
        RunStyle::TripleBean,
        1.1,
        StitchParams::run_default(),
    ));
    // Wicker weave cross-hatch lines
    for i in 1..=3 {
        let y = 10.5 + (i as f64) * 3.1;
        doc.objects.push(run_obj(
            format!("basket_h_{i}"),
            "Wicker Horizontal Weave",
            "t_espresso",
            BezierPath::from_polyline(&[Point::new(24.2, y), Point::new(42.2, y)], false),
            RunStyle::Single,
            0.6,
            StitchParams::run_default(),
        ));
    }
    for i in 1..=4 {
        let x = 24.5 + (i as f64) * 3.4;
        doc.objects.push(run_obj(
            format!("basket_v_{i}"),
            "Wicker Vertical Weave",
            "t_espresso",
            BezierPath::from_polyline(&[Point::new(x, 10.5), Point::new(x + 0.6, 23.0)], false),
            RunStyle::Single,
            0.6,
            StitchParams::run_default(),
        ));
    }

    // 5. Overflowing meadow flowers in the front basket + meadow grass wisps below wheels
    for (idx, &(bx, by, tx, ty)) in [
        (27.0, 23.0, 22.0, 32.0),
        (32.0, 23.0, 30.0, 34.5),
        (36.0, 23.0, 41.0, 33.5),
        (40.0, 23.0, 46.5, 29.0),
    ]
    .iter()
    .enumerate()
    {
        doc.objects.push(satin_obj(
            format!("basket_leaf_{idx}"),
            "Basket Bouquet Leaf",
            "t_sage",
            petal_rail(Point::new(bx, by), Point::new(tx, ty), 2.3, 0.6),
            StitchParams::satin_default(),
        ));
    }
    doc.objects.push(motif_obj(
        "basket_poppy",
        "Basket Crimson Poppy",
        "t_crimson",
        "daisy_bloom",
        Point::new(33.5, 29.5),
        0.55,
        0.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "basket_lav",
        "Basket Lavender Blossoms",
        "t_lavender",
        "daisy_bloom",
        Point::new(26.5, 27.5),
        0.46,
        20.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "basket_ochre",
        "Basket Buttercup Blossom",
        "t_ochre",
        "daisy_bloom",
        Point::new(40.5, 27.5),
        0.48,
        10.0,
        StitchParams::satin_default(),
    ));

    // Ground meadow line & charming Tambour Script caption
    doc.objects.push(run_obj(
        "meadow_road",
        "Cobble Road Seam",
        "t_sage",
        BezierPath::from_polyline(&[Point::new(-52.0, -35.0), Point::new(52.0, -35.0)], false),
        RunStyle::TripleBean,
        1.0,
        StitchParams::run_default(),
    ));
    doc.objects.push(text_obj(
        "velo_script",
        "Atelier Velo Script Header",
        "t_espresso",
        "Atelier Velo",
        "tambour_script",
        13.0,
        0.4,
        TextEnvelope::Wave {
            amplitude_mm: 2.0,
            cycles: 0.5,
        },
        Point::new(-1.5, 46.0),
        0.0,
        TextStitchMode::Satin,
        StitchParams::satin_default(),
    ));

    doc
}

// ===========================================================================
// 16. BOTANICAL BOOKMARK (130×180 mm, RawLinen — 46×148 mm filigree + CrossStitch)
// ===========================================================================

pub(crate) fn botanical_bookmark() -> TambourDocument {
    let mut doc = base_doc(
        "botanical-bookmark",
        "Heirloom Botanical Bookmark",
        "Tall slender 46×148 mm scalloped brass filigree bookmark with CrossStitch sage lattice infill panels and centered vertical botanical blooms.",
        HoopSpec::hoop_130x180(),
        FabricType::RawLinen,
    );

    // 1. Scalloped Brass Gold outer lace bookmark perimeter (44×144 mm)
    let mut scallop_p = StitchParams::run_default();
    scallop_p.motif_id = Some("scallop_arch".into());
    let left_edge =
        BezierPath::from_polyline(&[Point::new(-21.0, -64.0), Point::new(-21.0, 56.0)], false);
    let right_edge =
        BezierPath::from_polyline(&[Point::new(21.0, 56.0), Point::new(21.0, -64.0)], false);
    doc.objects.push(run_obj(
        "bm_scallop_l",
        "Left Scalloped Lace Edge",
        "t_gold",
        left_edge,
        RunStyle::MotifRun,
        3.2,
        scallop_p.clone(),
    ));
    doc.objects.push(run_obj(
        "bm_scallop_r",
        "Right Scalloped Lace Edge",
        "t_gold",
        right_edge,
        RunStyle::MotifRun,
        3.2,
        scallop_p,
    ));
    // Pointed cathedral top arch & bottom finial + tassel eyelet ring
    let top_arch = sample_quad(
        Point::new(-21.0, 56.0),
        Point::new(0.0, 74.0),
        Point::new(21.0, 56.0),
        18,
    );
    let bot_point = vec![
        Point::new(-21.0, -64.0),
        Point::new(0.0, -73.0),
        Point::new(21.0, -64.0),
    ];
    doc.objects.push(satin_obj(
        "bm_top_arch",
        "Bookmark Cathedral Arch",
        "t_gold",
        smooth_satin_rail(&top_arch, 2.6),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bm_bot_finial",
        "Bookmark Bottom Point",
        "t_gold",
        smooth_satin_rail(&bot_point, 2.4),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bm_eyelet",
        "Tassel Eyelet Ring",
        "t_gold",
        satin_ring(Point::new(0.0, 58.0), 3.6, 1.9, 20),
        StitchParams::satin_default(),
    ));
    doc.objects.push(run_obj(
        "bm_inner_rail",
        "Gold Inner Hairline Frame",
        "t_gold",
        rounded_rect_path(Point::new(0.0, -4.0), 35.0, 114.0, 5.0),
        RunStyle::TripleBean,
        0.9,
        StitchParams::run_default(),
    ));

    // 2. Botanical Sage CrossStitch lattice panels (upper & lower heirloom grids!)
    let mut cross_p = StitchParams::fill_default(45.0);
    cross_p.density_mm = 2.4;
    cross_p.underlay.clear();
    doc.objects.push(fill_obj(
        "bm_cross_top",
        "Upper Cross-Stitch Panel",
        "t_sage",
        BezierPath::rect(Point::new(0.0, 32.0), 28.0, 32.0),
        Vec::new(),
        FillPattern::CrossStitch,
        cross_p.clone(),
    ));
    doc.objects.push(fill_obj(
        "bm_cross_bot",
        "Lower Cross-Stitch Panel",
        "t_sage",
        BezierPath::rect(Point::new(0.0, -40.0), 28.0, 32.0),
        Vec::new(),
        FillPattern::CrossStitch,
        cross_p,
    ));

    // 3. Central vertical botanical fern spine + chamomile daisy + crimson rose buds
    doc.objects.push(motif_obj(
        "bm_fern_upper",
        "Upper Vertical Fern",
        "t_forest",
        "fern_frond",
        Point::new(0.0, 14.0),
        0.82,
        0.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "bm_fern_lower",
        "Lower Vertical Fern",
        "t_forest",
        "fern_frond",
        Point::new(0.0, -22.0),
        0.82,
        180.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "bm_center_daisy",
        "Center Chamomile Daisy",
        "t_ivory",
        "daisy_bloom",
        Point::new(0.0, -4.0),
        1.15,
        0.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bm_daisy_button",
        "Daisy Honey Center",
        "t_ochre",
        satin_ring(Point::new(0.0, -4.0), 2.1, 2.4, 16),
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "bm_rose_top",
        "Upper Crimson Bud",
        "t_crimson",
        "rose_bud",
        Point::new(0.0, 32.0),
        0.85,
        0.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "bm_rose_bot",
        "Lower Crimson Bud",
        "t_crimson",
        "rose_bud",
        Point::new(0.0, -40.0),
        0.85,
        180.0,
        StitchParams::satin_default(),
    ));

    doc
}

// ===========================================================================
// 17. SUNSET AUTODIGITIZE (100×100 mm, DuckCanvas — layered Madeira coastal sunset)
// ===========================================================================

pub(crate) fn sunset_autodigitize() -> TambourDocument {
    let mut doc = base_doc(
        "sunset-autodigitize",
        "Coastal Sunset Badge",
        "Coastal sunset medallion palette-matched in authentic Madeira Rayon 40 threads: coral/ochre sky bands, contour sun disc, wave-stitched sea, and pine headland.",
        HoopSpec::hoop_100x100(),
        FabricType::DuckCanvas,
    );

    let r = 38.0;
    let sun_c = Point::new(0.0, 2.0);
    let sun_r = 12.2;

    // Helper: circular chord slice between y_low and y_high inside circle radius `r`
    let band_poly = |y_low: f64, y_high: f64| -> BezierPath {
        let a_low = (y_low / r).clamp(-1.0, 1.0).asin();
        let a_high = (y_high / r).clamp(-1.0, 1.0).asin();
        let mut pts = sample_arc(Point::new(0.0, 0.0), r, r, a_low, a_high, 14);
        let left_arc = sample_arc(Point::new(0.0, 0.0), r, r, PI - a_high, PI - a_low, 14);
        pts.extend(left_arc);
        BezierPath::from_polyline(&dedupe_polyline(&pts, 0.05), true)
    };

    // 1. Coral upper sunset sky band (y = 14..38)
    doc.objects.push(fill_obj(
        "sky_upper_coral",
        "Upper Sunset Coral Band",
        "t_coral",
        band_poly(13.5, 38.0),
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(0.0),
    ));

    // 2. Honey Ochre mid sky band (y = -4..14) with circular hole for setting sun
    doc.objects.push(fill_obj(
        "sky_mid_ochre",
        "Mid Sunset Amber Band (Sun Hole)",
        "t_ochre",
        band_poly(-4.0, 14.0),
        vec![BezierPath::circle(sun_c, sun_r)],
        FillPattern::TatamiStandard,
        StitchParams::fill_default(0.0),
    ));

    // 3. Bright Marigold setting sun disc
    doc.objects.push(fill_obj(
        "sunset_sun",
        "Setting Marigold Sun",
        "t_marigold",
        BezierPath::circle(sun_c, sun_r - 0.2),
        Vec::new(),
        FillPattern::Contour,
        StitchParams::fill_default(0.0),
    ));

    // 4. Midnight Navy lower ocean with Wave fill
    let mut sea_p = StitchParams::fill_default(0.0);
    sea_p.wave_amplitude_mm = 1.6;
    sea_p.wave_period_mm = 11.0;
    doc.objects.push(fill_obj(
        "coastal_sea",
        "Coastal Navy Ocean (Wave)",
        "t_navy",
        band_poly(-38.0, -3.5),
        Vec::new(),
        FillPattern::Wave,
        sea_p,
    ));

    // 5. Shimmering gold sun reflection bars on ocean + ivory sea-foam wave accents
    for (idx, &(y, hw)) in [
        (-8.5, 11.0),
        (-13.5, 8.8),
        (-18.5, 6.4),
        (-23.5, 4.2),
        (-28.0, 2.4),
    ]
    .iter()
    .enumerate()
    {
        doc.objects.push(satin_obj(
            format!("sun_reflect_{idx}"),
            "Gold Water Reflection",
            "t_gold",
            smooth_satin_rail(&[Point::new(-hw, y), Point::new(hw, y)], 1.7),
            StitchParams::satin_default(),
        ));
    }
    for (idx, &(cx, y)) in [(-18.0, -15.0), (20.0, -12.0), (14.0, -25.0)]
        .iter()
        .enumerate()
    {
        let foam = sample_quad(
            Point::new(cx - 7.5, y),
            Point::new(cx, y + 2.0),
            Point::new(cx + 7.5, y),
            8,
        );
        doc.objects.push(run_obj(
            format!("sea_foam_{idx}"),
            "Ivory Wave Crest",
            "t_slate",
            BezierPath::from_polyline(&foam, false),
            RunStyle::TripleBean,
            0.9,
            StitchParams::run_default(),
        ));
    }

    // 6. Dark coastal rocky headland silhouette on left + 3 coastal pines + 2 soaring gulls
    let headland = BezierPath::from_polyline(
        &[
            Point::new(-37.8, -4.0),
            Point::new(-34.0, 2.5),
            Point::new(-23.0, 4.5),
            Point::new(-14.0, -1.0),
            Point::new(-11.0, -4.5),
            Point::new(-37.8, -4.5),
        ],
        true,
    );
    doc.objects.push(fill_obj(
        "coastal_headland",
        "Rocky Coastal Headland",
        "t_charcoal",
        headland,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(15.0),
    ));
    for (idx, &(px, py, sc)) in [(-30.0, 8.0, 0.42), (-24.0, 10.5, 0.55), (-18.0, 7.2, 0.38)]
        .iter()
        .enumerate()
    {
        doc.objects.push(motif_obj(
            format!("coast_pine_{idx}"),
            "Headland Pine Silhouette",
            "t_charcoal",
            "pine_tree",
            Point::new(px, py),
            sc,
            0.0,
            StitchParams::fill_default(90.0),
        ));
    }
    for (idx, &(gx, gy, sc)) in [(18.0, 22.0, 1.0), (25.0, 17.5, 0.78)].iter().enumerate() {
        let gull = [
            Point::new(gx - 4.5 * sc, gy + 1.2 * sc),
            Point::new(gx - 2.0 * sc, gy + 2.4 * sc),
            Point::new(gx, gy),
            Point::new(gx + 2.0 * sc, gy + 2.4 * sc),
            Point::new(gx + 4.5 * sc, gy + 1.2 * sc),
        ];
        doc.objects.push(run_obj(
            format!("seabird_{idx}"),
            "Soaring Seabird",
            "t_charcoal",
            BezierPath::from_polyline(&gull, false),
            RunStyle::TripleBean,
            0.8,
            StitchParams::run_default(),
        ));
    }

    // 7. Crisp Warm Ivory circular merrowed badge ring
    doc.objects.push(satin_obj(
        "sunset_border",
        "Ivory Merrowed Badge Ring",
        "t_ivory",
        satin_ring(Point::new(0.0, 0.0), 39.2, 3.4, 56),
        StitchParams::satin_default(),
    ));

    doc
}

// ===========================================================================
// 18. JACKET-BACK BANNER (360×260 mm, IndigoDenim — 260×170 mm Multi-Hoop hero!)
// ===========================================================================

pub(crate) fn jacket_back_banner() -> TambourDocument {
    let mut doc = base_doc(
        "jacket-back-banner",
        "Atelier Jacket-Back Crest",
        "Oversized 260×170 mm winged studio jacket-back crest designed for commercial hoops or automatic multi-hoop splitting across two 130×180 mm hoops.",
        HoopSpec::hoop_360x260(),
        FabricType::IndigoDenim,
    );

    // 1. Central Midnight Navy shield disc backing (r = 35 mm)
    doc.objects.push(fill_obj(
        "crest_center_backing",
        "Central Navy Shield Disc",
        "t_navy",
        BezierPath::circle(Point::new(0.0, 0.0), 34.5),
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(45.0),
    ));

    // 2. Raw Brass Gold: mathematically concentric top & lower rocker banners, symmetrical wings, crest
    // Top rocker concentric with top_rocker_text center (0, -96), text radius 168 (r in 160.5..175.5)
    let top_c = Point::new(0.0, -96.0);
    let top_a0 = (55.0_f64).to_radians();
    let top_a1 = (125.0_f64).to_radians();
    let top_r_out = 183.0;
    let top_r_in = 153.0;
    let top_outer = sample_arc(top_c, top_r_out, top_r_out, top_a1, top_a0, 32);
    let top_inner = sample_arc(top_c, top_r_in, top_r_in, top_a1, top_a0, 30);
    doc.objects.push(satin_obj(
        "top_rocker_outer",
        "Top Rocker Outer Brass Rail",
        "t_gold",
        smooth_satin_rail(&top_outer, 4.2),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "top_rocker_inner",
        "Top Rocker Inner Brass Rail",
        "t_gold",
        smooth_satin_rail(&top_inner, 3.6),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "top_rocker_cap_l",
        "Top Rocker Left Cap",
        "t_gold",
        smooth_satin_rail(
            &[
                *top_outer.first().unwrap_or(&Point::new(-105.0, 54.0)),
                *top_inner.first().unwrap_or(&Point::new(-88.0, 29.0)),
            ],
            3.8,
        ),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "top_rocker_cap_r",
        "Top Rocker Right Cap",
        "t_gold",
        smooth_satin_rail(
            &[
                *top_outer.last().unwrap_or(&Point::new(105.0, 54.0)),
                *top_inner.last().unwrap_or(&Point::new(88.0, 29.0)),
            ],
            3.8,
        ),
        StitchParams::satin_default(),
    ));

    // Lower scroll rocker concentric with bot_rocker_text center (0, 102), text radius 172 (r in 166..178)
    let bot_c = Point::new(0.0, 102.0);
    let bot_a0 = (-124.0_f64).to_radians();
    let bot_a1 = (-56.0_f64).to_radians();
    let bot_r_out = 186.0;
    let bot_r_in = 158.0;
    let bot_outer = sample_arc(bot_c, bot_r_out, bot_r_out, bot_a0, bot_a1, 30);
    let bot_inner = sample_arc(bot_c, bot_r_in, bot_r_in, bot_a0, bot_a1, 28);
    doc.objects.push(satin_obj(
        "bot_rocker_outer",
        "Lower Rocker Outer Brass Rail",
        "t_gold",
        smooth_satin_rail(&bot_outer, 4.0),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bot_rocker_inner",
        "Lower Rocker Inner Brass Rail",
        "t_gold",
        smooth_satin_rail(&bot_inner, 3.4),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bot_rocker_cap_l",
        "Lower Rocker Left Cap",
        "t_gold",
        smooth_satin_rail(
            &[
                *bot_outer.first().unwrap_or(&Point::new(-117.0, -34.0)),
                *bot_inner.first().unwrap_or(&Point::new(-99.0, -13.0)),
            ],
            3.6,
        ),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bot_rocker_cap_r",
        "Lower Rocker Right Cap",
        "t_gold",
        smooth_satin_rail(
            &[
                *bot_outer.last().unwrap_or(&Point::new(117.0, -34.0)),
                *bot_inner.last().unwrap_or(&Point::new(99.0, -13.0)),
            ],
            3.6,
        ),
        StitchParams::satin_default(),
    ));

    // Symmetrical Sweeping Heraldic Wings (7 layered tapered feathers on left & right, spanning x = ±128 mm!)
    let feather_specs = [
        (16.0, 128.0, 22.0, 6.2, 4.0),
        (10.0, 118.0, 12.0, 5.8, 3.2),
        (4.0, 108.0, 2.0, 5.4, 2.5),
        (-2.0, 96.0, -7.0, 5.0, 1.8),
        (-8.0, 84.0, -15.0, 4.6, 1.4),
        (-14.0, 72.0, -22.0, 4.2, 1.0),
        (-19.0, 58.0, -28.0, 3.8, 0.8),
    ];
    for (side, sx) in [("l", -1.0), ("r", 1.0)] {
        for (i, &(by, tx, ty, w, bulge)) in feather_specs.iter().enumerate() {
            let base = Point::new(sx * 36.0, by);
            let tip = Point::new(sx * tx, ty);
            let th = if i % 2 == 0 { "t_gold" } else { "t_ochre" };
            doc.objects.push(satin_obj(
                format!("wing_{side}_f{i}"),
                format!("Heraldic Wing Feather ({side}) {}", i + 1),
                th,
                petal_rail(base, tip, w, sx * bulge),
                StitchParams::satin_default(),
            ));
        }
    }

    // Central tambour hoop double ring + sunburst + compass rose
    doc.objects.push(satin_obj(
        "center_hoop_outer",
        "Central Crest Gold Ring",
        "t_gold",
        satin_ring(Point::new(0.0, 0.0), 36.0, 4.0, 56),
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "center_sunburst",
        "Central 12-Ray Sunburst",
        "t_ochre",
        "sunburst",
        Point::new(0.0, 0.0),
        2.1,
        15.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "center_compass",
        "Central Compass Emblem",
        "t_gold",
        "compass_rose",
        Point::new(0.0, 0.0),
        2.0,
        0.0,
        StitchParams::satin_default(),
    ));

    // 3. Atelier Crimson inner accent ring + center diamond heart
    doc.objects.push(satin_obj(
        "center_crimson_ring",
        "Crimson Inner Accent Ring",
        "t_crimson",
        satin_ring(Point::new(0.0, 0.0), 29.0, 2.4, 48),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "center_crimson_heart",
        "Crimson Center Diamond",
        "t_crimson",
        diamond_ray_rail(Point::new(0.0, -5.5), Point::new(0.0, 5.5), 1.0, 6.2, 0.5),
        StitchParams::satin_default(),
    ));

    // 4. Warm Ivory bold arched rocker lettering (exact concentric fit!) + 4 corner 5-point stars
    doc.objects.push(text_obj(
        "top_rocker_text",
        "Arched TAMBOUR ATELIER",
        "t_ivory",
        "TAMBOUR ATELIER",
        "atelier_block",
        15.0,
        1.4,
        TextEnvelope::ArcUp { radius_mm: 168.0 },
        top_c,
        0.0,
        TextStitchMode::Satin,
        StitchParams::satin_default(),
    ));
    doc.objects.push(text_obj(
        "bot_rocker_text",
        "Arched BELFAST · EST 2026",
        "t_ivory",
        "BELFAST · EST 2026",
        "atelier_block",
        11.5,
        1.3,
        TextEnvelope::ArcDown { radius_mm: 172.0 },
        bot_c,
        0.0,
        TextStitchMode::Satin,
        StitchParams::satin_default(),
    ));
    for (idx, &(sx, sy)) in [
        (-112.0, 44.0),
        (112.0, 44.0),
        (-106.0, -40.0),
        (106.0, -40.0),
    ]
    .iter()
    .enumerate()
    {
        doc.objects.push(motif_obj(
            format!("banner_star_{idx}"),
            format!("Banner Corner Star {}", idx + 1),
            "t_ivory",
            "star_5",
            Point::new(sx, sy),
            0.85,
            0.0,
            StitchParams::satin_default(),
        ));
    }

    doc
}
