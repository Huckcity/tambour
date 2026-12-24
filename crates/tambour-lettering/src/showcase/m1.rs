//! Handcrafted Showcase Projects #1 through #9 (M1 core showcase collection).

use std::f64::consts::PI;

use tambour_model::*;

use super::base_doc;
use crate::geom_util::*;

// ===========================================================================
// 1. ESPRESSO CUP PATCH (Free tier < 5,000 stitches, 100×100 mm, IndigoDenim)
// ===========================================================================

pub(crate) fn espresso_cup() -> TambourDocument {
    let mut doc = base_doc(
        "espresso-cup",
        "Espresso Cup Patch",
        "Free-tier starter patch (<5,000 stitches, 4×4\" hoop). Sculpted ceramic cup, dark espresso crema, brass saucer, steam curls, and circular badge ring.",
        HoopSpec::hoop_100x100(),
        FabricType::IndigoDenim,
    );

    let mut light_satin = StitchParams::satin_default();
    light_satin.density_mm = 0.50;
    light_satin.underlay = vec![UnderlayKind::CenterRun];

    let mut cup_fill = StitchParams::fill_default(12.0);
    cup_fill.density_mm = 0.50;
    cup_fill.stitch_length_mm = 3.8;
    cup_fill.underlay = vec![UnderlayKind::EdgeRun];

    let mut run_p = StitchParams::run_default();
    run_p.stitch_length_mm = 2.8;

    // --- Color Stop 1: Raw Brass Gold (badge ring, saucer, flanking sparkles) ---
    doc.objects.push(satin_obj(
        "badge_ring",
        "Merrowed Brass Badge Ring",
        "t_gold",
        satin_ring(Point::new(0.0, 0.0), 35.5, 3.0, 48),
        light_satin.clone(),
    ));
    doc.objects.push(run_obj(
        "badge_seam",
        "Inner Running Seam Ring",
        "t_gold",
        BezierPath::circle(Point::new(0.0, 0.0), 31.8),
        RunStyle::Single,
        0.5,
        run_p.clone(),
    ));
    // Sculpted curved brass saucer (clear of cup bottom to prevent buildup)
    let saucer_pts = sample_quad(
        Point::new(-23.0, -18.0),
        Point::new(0.0, -23.0),
        Point::new(23.0, -18.0),
        18,
    );
    let saucer_w: Vec<f64> = (0..saucer_pts.len())
        .map(|i| {
            let t = i as f64 / (saucer_pts.len() - 1) as f64;
            2.0 + 2.2 * (PI * t).sin()
        })
        .collect();
    doc.objects.push(satin_obj(
        "brass_saucer",
        "Brass Saucer",
        "t_gold",
        tapered_satin_rail(&saucer_pts, &saucer_w, true),
        light_satin.clone(),
    ));
    // Flanking café sparkles
    for (tag, sx) in [("sparkle_l", -25.5), ("sparkle_r", 25.5)] {
        doc.objects.push(satin_obj(
            format!("{tag}_v"),
            "Café Sparkle Vertical",
            "t_gold",
            diamond_ray_rail(Point::new(sx, -2.5), Point::new(sx, 3.5), 0.7, 2.0, 0.5),
            light_satin.clone(),
        ));
        doc.objects.push(satin_obj(
            format!("{tag}_h"),
            "Café Sparkle Horizontal",
            "t_gold",
            diamond_ray_rail(
                Point::new(sx - 2.6, 0.5),
                Point::new(sx + 2.6, 0.5),
                0.7,
                1.8,
                0.5,
            ),
            light_satin.clone(),
        ));
    }

    // --- Color Stop 2: Warm Ivory (ceramic cup body, handle, front rim, steam curls) ---
    let cup_outline = smooth_closed_path(
        &[
            Point::new(-14.2, 0.4),
            Point::new(0.0, 1.4),
            Point::new(14.2, 0.4),
            Point::new(13.4, -6.2),
            Point::new(9.8, -13.6),
            Point::new(0.0, -15.6),
            Point::new(-9.8, -13.6),
            Point::new(-13.4, -6.2),
        ],
        5,
    );
    doc.objects.push(fill_obj(
        "cup_body",
        "Ceramic Espresso Cup",
        "t_ivory",
        cup_outline,
        Vec::new(),
        FillPattern::TatamiStandard,
        cup_fill,
    ));
    // Curved cup handle on right (begins cleanly outside cup edge)
    let handle = sample_cubic(
        Point::new(14.6, 0.0),
        Point::new(23.5, 1.2),
        Point::new(23.2, -11.0),
        Point::new(12.8, -11.4),
        16,
    );
    let handle_w: Vec<f64> = (0..handle.len())
        .map(|i| {
            let t = i as f64 / (handle.len() - 1) as f64;
            2.2 + 0.9 * (PI * t).sin()
        })
        .collect();
    doc.objects.push(satin_obj(
        "cup_handle",
        "Curved Cup Handle",
        "t_ivory",
        tapered_satin_rail(&handle, &handle_w, true),
        light_satin.clone(),
    ));
    // Crisp satin front lip across cup rim (sits cleanly between cup body and coffee surface)
    let rim_lip = sample_quad(
        Point::new(-13.0, 1.8),
        Point::new(0.0, -0.4),
        Point::new(13.0, 1.8),
        16,
    );
    let mut rim_satin = light_satin.clone();
    rim_satin.density_mm = 0.62;
    rim_satin.underlay.clear();
    doc.objects.push(satin_obj(
        "cup_rim",
        "Cup Rim Highlight",
        "t_ivory",
        smooth_satin_rail(&rim_lip, 1.5),
        rim_satin,
    ));
    // Two graceful sinuous steam wisps rising above the cup (no underlay needed on delicate curls)
    let mut steam_satin = light_satin.clone();
    steam_satin.density_mm = 0.56;
    steam_satin.underlay.clear();
    let steam_l = sample_cubic(
        Point::new(-5.2, 8.6),
        Point::new(-10.2, 13.8),
        Point::new(-0.8, 19.4),
        Point::new(-5.5, 25.8),
        16,
    );
    let steam_w: Vec<f64> = (0..steam_l.len())
        .map(|i| {
            let t = i as f64 / (steam_l.len() - 1) as f64;
            1.0 + 1.1 * (PI * t).sin()
        })
        .collect();
    doc.objects.push(satin_obj(
        "steam_left",
        "Steam Curl Left",
        "t_ivory",
        tapered_satin_rail(&steam_l, &steam_w, true),
        steam_satin.clone(),
    ));
    let steam_r = sample_cubic(
        Point::new(4.6, 9.0),
        Point::new(9.8, 14.2),
        Point::new(0.8, 20.4),
        Point::new(5.8, 26.8),
        16,
    );
    doc.objects.push(satin_obj(
        "steam_right",
        "Steam Curl Right",
        "t_ivory",
        tapered_satin_rail(&steam_r, &steam_w, true),
        steam_satin,
    ));

    // --- Color Stop 3: Dark Espresso (rich coffee surface & saucer shadow) ---
    let mut coffee_fill = StitchParams::fill_default(0.0);
    coffee_fill.density_mm = 0.58;
    coffee_fill.underlay.clear();
    doc.objects.push(fill_obj(
        "espresso_surface",
        "Dark Espresso Surface",
        "t_espresso",
        BezierPath::ellipse(Point::new(0.0, 3.6), 11.4, 2.5),
        Vec::new(),
        FillPattern::TatamiStandard,
        coffee_fill,
    ));
    let saucer_shadow = sample_quad(
        Point::new(-13.5, -22.8),
        Point::new(0.0, -24.6),
        Point::new(13.5, -22.8),
        12,
    );
    doc.objects.push(run_obj(
        "saucer_shadow",
        "Saucer Shadow Stitch",
        "t_espresso",
        BezierPath::from_polyline(&saucer_shadow, false),
        RunStyle::TripleBean,
        0.9,
        run_p.clone(),
    ));

    // --- Color Stop 4: Honey Ochre (golden crema highlight arc) ---
    let crema = sample_arc(Point::new(0.0, 3.8), 7.6, 1.3, 0.15 * PI, 0.85 * PI, 12);
    doc.objects.push(run_obj(
        "crema_swirl",
        "Golden Crema Highlight",
        "t_ochre",
        BezierPath::from_polyline(&crema, false),
        RunStyle::Single,
        0.8,
        run_p,
    ));

    doc
}

// ===========================================================================
// 2. VARSITY MONOGRAM (100×100 mm, IndigoDenim — gold satin A·G·B + shield)
// ===========================================================================

pub(crate) fn varsity_monogram() -> TambourDocument {
    let mut doc = base_doc(
        "varsity-monogram",
        "Varsity Monogram",
        "Collegiate varsity heater shield patch with Atelier Block gold satin A·G·B, crimson trim, and navy backing.",
        HoopSpec::hoop_100x100(),
        FabricType::IndigoDenim,
    );

    let shield_pts = build_shield_polygon(37.0, 41.0);
    let inner_shield = build_shield_polygon(32.5, 36.0);

    // 1. Midnight Navy shield backing fill
    doc.objects.push(fill_obj(
        "shield_fill",
        "Navy Varsity Shield Fill",
        "t_navy",
        BezierPath::from_polyline(&shield_pts, true),
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(45.0),
    ));

    // 2. Atelier Crimson inner pinstripe shield + flanking collegiate stars
    doc.objects.push(run_obj(
        "crimson_inner_shield",
        "Crimson Inner Shield Trim",
        "t_crimson",
        BezierPath::from_polyline(&inner_shield, true),
        RunStyle::SatinBorder,
        2.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "top_star",
        "Top Varsity Star",
        "t_crimson",
        "star_5",
        Point::new(0.0, 26.0),
        0.62,
        0.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bar_left",
        "Left Varsity Bar",
        "t_crimson",
        smooth_satin_rail(&[Point::new(-22.0, -16.5), Point::new(-7.0, -16.5)], 2.2),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bar_right",
        "Right Varsity Bar",
        "t_crimson",
        smooth_satin_rail(&[Point::new(7.0, -16.5), Point::new(22.0, -16.5)], 2.2),
        StitchParams::satin_default(),
    ));

    // 3. Raw Brass Gold heavy outer satin shield border + bold Atelier Block A·G·B
    let top_s = sample_quad(
        Point::new(-37.0, 32.0),
        Point::new(0.0, 38.5),
        Point::new(37.0, 32.0),
        16,
    );
    let left_s = sample_cubic(
        Point::new(-37.0, 32.0),
        Point::new(-38.0, 2.0),
        Point::new(-28.0, -24.0),
        Point::new(0.0, -40.5),
        18,
    );
    let right_s = sample_cubic(
        Point::new(0.0, -40.5),
        Point::new(28.0, -24.0),
        Point::new(38.0, 2.0),
        Point::new(37.0, 32.0),
        18,
    );
    doc.objects.push(satin_obj(
        "shield_top",
        "Gold Shield Crown Border",
        "t_gold",
        smooth_satin_rail(&top_s, 3.4),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "shield_left",
        "Gold Shield Left Border",
        "t_gold",
        smooth_satin_rail(&left_s, 3.4),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "shield_right",
        "Gold Shield Right Border",
        "t_gold",
        smooth_satin_rail(&right_s, 3.4),
        StitchParams::satin_default(),
    ));

    // Crisp ivory varsity drop-outline shadow behind gold letters (TripleBean for zero density spike)
    doc.objects.push(text_obj(
        "monogram_outline",
        "Monogram Highlight Offset",
        "t_ivory",
        "A·G·B",
        "atelier_block",
        17.5,
        1.0,
        TextEnvelope::Straight,
        Point::new(0.7, 3.3),
        0.0,
        TextStitchMode::TripleBean,
        StitchParams::run_default(),
    ));
    doc.objects.push(text_obj(
        "monogram_main",
        "Gold Satin A·G·B",
        "t_gold",
        "A·G·B",
        "atelier_block",
        17.5,
        1.0,
        TextEnvelope::Straight,
        Point::new(0.0, 4.0),
        0.0,
        TextStitchMode::Satin,
        StitchParams::satin_default(),
    ));
    doc.objects.push(text_obj(
        "varsity_year",
        "Est 26 Micro Caption",
        "t_ivory",
        "EST 26",
        "micro_run",
        5.5,
        0.9,
        TextEnvelope::Straight,
        Point::new(0.0, -25.0),
        0.0,
        TextStitchMode::TripleBean,
        StitchParams::run_default(),
    ));

    doc
}

fn build_shield_polygon(hw: f64, hh: f64) -> Vec<Point> {
    let mut pts = sample_quad(
        Point::new(-hw, hh * 0.78),
        Point::new(0.0, hh * 0.94),
        Point::new(hw, hh * 0.78),
        12,
    );
    let right = sample_cubic(
        Point::new(hw, hh * 0.78),
        Point::new(hw * 1.03, hh * 0.05),
        Point::new(hw * 0.76, -hh * 0.58),
        Point::new(0.0, -hh * 0.99),
        14,
    );
    let left = sample_cubic(
        Point::new(0.0, -hh * 0.99),
        Point::new(-hw * 0.76, -hh * 0.58),
        Point::new(-hw * 1.03, hh * 0.05),
        Point::new(-hw, hh * 0.78),
        14,
    );
    pts.extend(right.into_iter().skip(1));
    pts.extend(left.into_iter().skip(1));
    dedupe_polyline(&pts, 0.05)
}

// ===========================================================================
// 3. LAVENDER SPRIG (100×100 mm, RawLinen — 3 arched stalks + 26 florets + bow)
// ===========================================================================

pub(crate) fn lavender_sprig() -> TambourDocument {
    let mut doc = base_doc(
        "lavender-sprig",
        "Provençal Lavender Sprig",
        "Three graceful botanical sage stem-stitch stalks with paired tapered leaves, 26 alternating lavender & violet satin florets, and a crimson satin bow.",
        HoopSpec::hoop_100x100(),
        FabricType::RawLinen,
    );

    let stalks: [(&str, Vec<Point>); 3] = [
        (
            "left",
            sample_cubic(
                Point::new(3.5, -36.0),
                Point::new(-2.0, -16.0),
                Point::new(-12.5, 4.0),
                Point::new(-18.0, 29.0),
                20,
            ),
        ),
        (
            "center",
            sample_cubic(
                Point::new(0.0, -39.0),
                Point::new(1.2, -14.0),
                Point::new(-1.5, 10.0),
                Point::new(1.8, 37.5),
                22,
            ),
        ),
        (
            "right",
            sample_cubic(
                Point::new(-3.5, -36.0),
                Point::new(3.0, -15.0),
                Point::new(13.5, 3.0),
                Point::new(19.0, 27.0),
                20,
            ),
        ),
    ];

    // 1. Botanical Sage stem-stitch stalks + paired slender leaves
    for (tag, spine) in &stalks {
        doc.objects.push(run_obj(
            format!("stalk_{tag}"),
            format!("Lavender Stalk ({tag})"),
            "t_sage",
            BezierPath::from_polyline(spine, false),
            RunStyle::StemStitch,
            1.7,
            StitchParams::run_default(),
        ));
    }

    let leaves = [
        (Point::new(-2.5, -16.0), Point::new(-19.5, -3.5), 2.8, 2.2),
        (Point::new(-1.0, -12.0), Point::new(-15.5, 5.0), 2.5, 1.8),
        (Point::new(2.5, -16.0), Point::new(20.0, -4.0), 2.8, -2.2),
        (Point::new(1.0, -11.5), Point::new(15.5, 5.5), 2.5, -1.8),
        (Point::new(0.0, -9.0), Point::new(-8.5, 6.5), 2.3, 1.4),
        (Point::new(0.5, -8.5), Point::new(9.5, 6.0), 2.3, -1.4),
    ];
    let mut forest_leaves = Vec::new();
    for (idx, &(base, tip, w, bulge)) in leaves.iter().enumerate() {
        let is_forest = idx % 2 == 0;
        let obj = satin_obj(
            format!("leaf_{idx}"),
            format!("Lavender Leaf {}", idx + 1),
            if is_forest { "t_forest" } else { "t_sage" },
            petal_rail(base, tip, w, bulge),
            StitchParams::satin_default(),
        );
        if is_forest {
            forest_leaves.push(obj);
        } else {
            doc.objects.push(obj);
        }
    }
    doc.objects.extend(forest_leaves);

    // 2. 26 clustered angled satin florets grouped cleanly by thread color (Violet shadow, then Lavender sunlit)
    let mut floret_idx = 0usize;
    let mut violet_florets = Vec::new();
    let mut lavender_florets = Vec::new();
    for (s_idx, (_tag, spine)) in stalks.iter().enumerate() {
        let cum = cumulative_lengths(spine);
        let total = *cum.last().unwrap_or(&1.0);
        let pairs = if s_idx == 1 { 5 } else { 4 };
        for k in 0..pairs {
            let frac = 0.50 + 0.44 * (k as f64 / pairs as f64);
            let (pos, tan) = sample_polyline_at(spine, &cum, total * frac);
            let perp = tan.perp();
            let scale = 1.0 - 0.18 * (k as f64 / pairs as f64);
            let flen = 5.6 * scale;
            let fw = 3.0 * scale;

            let dir_l = tan.scale(0.68).add(perp.scale(0.73)).normalize();
            let dir_r = tan.scale(0.68).sub(perp.scale(0.73)).normalize();

            let left_violet = (k + s_idx) % 2 == 0;
            let obj_l = satin_obj(
                format!("floret_{floret_idx}"),
                format!("Lavender Floret {}", floret_idx + 1),
                if left_violet {
                    "t_violet"
                } else {
                    "t_lavender"
                },
                petal_rail(pos, pos.add(dir_l.scale(flen)), fw, 0.4),
                StitchParams::satin_default(),
            );
            if left_violet {
                violet_florets.push(obj_l);
            } else {
                lavender_florets.push(obj_l);
            }
            floret_idx += 1;

            let obj_r = satin_obj(
                format!("floret_{floret_idx}"),
                format!("Lavender Floret {}", floret_idx + 1),
                if left_violet {
                    "t_lavender"
                } else {
                    "t_violet"
                },
                petal_rail(pos, pos.add(dir_r.scale(flen)), fw, -0.4),
                StitchParams::satin_default(),
            );
            if left_violet {
                lavender_florets.push(obj_r);
            } else {
                violet_florets.push(obj_r);
            }
            floret_idx += 1;
        }
        // Apical crowning bud at tip of each stalk
        let (tip_p, tip_t) = sample_polyline_at(spine, &cum, total);
        lavender_florets.push(satin_obj(
            format!("floret_tip_{s_idx}"),
            format!("Lavender Crown Bud {}", s_idx + 1),
            "t_lavender",
            petal_rail(tip_p, tip_p.add(tip_t.scale(5.4)), 2.8, 0.0),
            StitchParams::satin_default(),
        ));
    }
    doc.objects.extend(violet_florets);
    doc.objects.extend(lavender_florets);

    // 3. Atelier Crimson tied satin ribbon bow at stem crossing (0, -21)
    let bow_l = sample_cubic(
        Point::new(-1.0, -20.5),
        Point::new(-16.0, -14.5),
        Point::new(-16.5, -26.0),
        Point::new(-1.2, -22.0),
        16,
    );
    let bow_r = sample_cubic(
        Point::new(1.0, -20.5),
        Point::new(16.0, -14.5),
        Point::new(16.5, -26.0),
        Point::new(1.2, -22.0),
        16,
    );
    let tail_l = sample_quad(
        Point::new(-1.0, -21.5),
        Point::new(-8.5, -27.5),
        Point::new(-12.0, -36.0),
        12,
    );
    let tail_r = sample_quad(
        Point::new(1.0, -21.5),
        Point::new(8.0, -28.0),
        Point::new(11.5, -35.5),
        12,
    );
    doc.objects.push(satin_obj(
        "bow_loop_l",
        "Crimson Bow Left Loop",
        "t_crimson",
        smooth_satin_rail(&bow_l, 2.6),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bow_loop_r",
        "Crimson Bow Right Loop",
        "t_crimson",
        smooth_satin_rail(&bow_r, 2.6),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bow_tail_l",
        "Crimson Bow Left Tail",
        "t_crimson",
        smooth_satin_rail(&tail_l, 2.4),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bow_tail_r",
        "Crimson Bow Right Tail",
        "t_crimson",
        smooth_satin_rail(&tail_r, 2.4),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "bow_knot",
        "Crimson Ribbon Knot",
        "t_crimson",
        smooth_satin_rail(&[Point::new(-3.2, -21.2), Point::new(3.2, -21.2)], 3.8),
        StitchParams::satin_default(),
    ));

    doc
}

// ===========================================================================
// 4. ATELIER CREST (130×180 mm, DuckCanvas — circular arched badge + laurels)
// ===========================================================================

pub(crate) fn atelier_crest() -> TambourDocument {
    let mut doc = base_doc(
        "atelier-crest",
        "Atelier Belfast Crest",
        "Circular double-ring heritage crest with arched Belfast Serif lettering, paired laurel branches, and central tambour compass emblem.",
        HoopSpec::hoop_130x180(),
        FabricType::DuckCanvas,
    );

    // 1. Midnight Navy: outer & inner framing satin rings + arched Belfast Serif typography
    doc.objects.push(satin_obj(
        "outer_ring",
        "Outer Navy Crest Ring",
        "t_navy",
        satin_ring(Point::new(0.0, 0.0), 50.0, 3.2, 56),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "inner_ring",
        "Inner Navy Medallion Ring",
        "t_navy",
        satin_ring(Point::new(0.0, 0.0), 29.0, 2.0, 44),
        StitchParams::satin_default(),
    ));
    doc.objects.push(text_obj(
        "top_arc_text",
        "Arched ATELIER BELFAST",
        "t_navy",
        "ATELIER BELFAST",
        "belfast_serif",
        8.6,
        0.9,
        TextEnvelope::ArcUp { radius_mm: 39.5 },
        Point::new(0.0, 0.0),
        0.0,
        TextStitchMode::Satin,
        StitchParams::satin_default(),
    ));
    doc.objects.push(text_obj(
        "bottom_arc_text",
        "Arched EST · 2026",
        "t_navy",
        "EST · 2026",
        "belfast_serif",
        7.8,
        1.1,
        TextEnvelope::ArcDown { radius_mm: 39.5 },
        Point::new(0.0, 0.0),
        0.0,
        TextStitchMode::Satin,
        StitchParams::satin_default(),
    ));

    // 2. Raw Brass Gold: decorative inner motif ring, compass-and-needle center, side stars
    let mut motif_run_params = StitchParams::run_default();
    motif_run_params.motif_id = Some("scallop_arch".into());
    doc.objects.push(run_obj(
        "gold_bead_ring",
        "Gold Scallop Bead Ring",
        "t_gold",
        BezierPath::circle(Point::new(0.0, 0.0), 46.2),
        RunStyle::MotifRun,
        2.2,
        motif_run_params,
    ));
    doc.objects.push(run_obj(
        "gold_inner_seam",
        "Gold Inner Seam Ring",
        "t_gold",
        BezierPath::circle(Point::new(0.0, 0.0), 32.0),
        RunStyle::TripleBean,
        0.9,
        StitchParams::run_default(),
    ));
    doc.objects.push(motif_obj(
        "center_compass",
        "Central Mariner Compass",
        "t_gold",
        "compass_rose",
        Point::new(0.0, 0.0),
        1.15,
        0.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "center_needle",
        "Tambour Needle Accent",
        "t_gold",
        "needle_thread",
        Point::new(0.0, 0.0),
        0.85,
        0.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "star_west",
        "West Divider Star",
        "t_gold",
        "star_5",
        Point::new(-39.5, 0.0),
        0.48,
        0.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "star_east",
        "East Divider Star",
        "t_gold",
        "star_5",
        Point::new(39.5, 0.0),
        0.48,
        0.0,
        StitchParams::satin_default(),
    ));

    // 3. Pine Forest: paired heraldic laurel branches framing the compass
    doc.objects.push(motif_obj(
        "laurel_l",
        "Left Laurel Branch",
        "t_forest",
        "laurel_branch_l",
        Point::new(-16.0, 0.0),
        1.05,
        0.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "laurel_r",
        "Right Laurel Branch",
        "t_forest",
        "laurel_branch_r",
        Point::new(16.0, 0.0),
        1.05,
        0.0,
        StitchParams::satin_default(),
    ));

    // 4. Atelier Crimson: center compass ruby jewel
    doc.objects.push(satin_obj(
        "compass_jewel",
        "Crimson Center Jewel",
        "t_crimson",
        diamond_ray_rail(Point::new(0.0, -3.2), Point::new(0.0, 3.2), 0.6, 3.6, 0.5),
        StitchParams::satin_default(),
    ));

    doc
}

// ===========================================================================
// 5. MOUNTAIN BADGE (100×100 mm, CottonTwill — hole sky, wave snow, satin pines)
// ===========================================================================

pub(crate) fn mountain_badge() -> TambourDocument {
    let mut doc = base_doc(
        "mountain-badge",
        "Alpine Mountain Badge",
        "Circular trail patch exercising hole-cut sky tatami, golden contour sun, wave-stitched alpine snow peaks, layered satin pine trees, and merrowed border.",
        HoopSpec::hoop_100x100(),
        FabricType::CottonTwill,
    );

    let r_inner = 38.5;
    let sun_center = Point::new(14.5, 19.5);
    let sun_r = 7.4;

    // 1. Alpine Sky upper dome with exact circular cutout hole for the golden sun
    let sky_arc = sample_arc(Point::new(0.0, 0.0), r_inner, r_inner, -0.30, PI + 0.30, 38);
    let sky_outer = BezierPath::from_polyline(&sky_arc, true);
    let sun_hole = BezierPath::circle(sun_center, sun_r);
    doc.objects.push(fill_obj(
        "alpine_sky",
        "Alpine Sky Tatami (Sun Hole)",
        "t_sky",
        sky_outer,
        vec![sun_hole],
        FillPattern::TatamiStandard,
        StitchParams::fill_default(0.0),
    ));

    // 2. Golden Alpine Sun Disc inside hole
    doc.objects.push(fill_obj(
        "alpine_sun",
        "Golden Alpine Sun",
        "t_marigold",
        BezierPath::circle(sun_center, sun_r - 0.2),
        Vec::new(),
        FillPattern::Contour,
        StitchParams::fill_default(0.0),
    ));

    // 3. Twin Alpine Mountain Peaks (Storm Slate lit faces + Midnight Navy shadow faces)
    let left_mtn = BezierPath::from_polyline(
        &[
            Point::new(-37.0, -10.5),
            Point::new(-10.5, 25.5),
            Point::new(14.5, -10.5),
        ],
        true,
    );
    let right_mtn = BezierPath::from_polyline(
        &[
            Point::new(-4.0, -10.5),
            Point::new(15.5, 16.5),
            Point::new(37.0, -10.5),
        ],
        true,
    );
    doc.objects.push(fill_obj(
        "peak_left",
        "West Alpine Peak",
        "t_slate",
        left_mtn,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(58.0),
    ));
    doc.objects.push(fill_obj(
        "peak_right",
        "East Alpine Peak",
        "t_slate",
        right_mtn,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(52.0),
    ));
    let shadow_l = BezierPath::from_polyline(
        &[
            Point::new(-10.5, 25.5),
            Point::new(-6.0, 8.0),
            Point::new(-1.5, -10.5),
            Point::new(14.5, -10.5),
        ],
        true,
    );
    doc.objects.push(fill_obj(
        "peak_shadow",
        "East Slope Shadow",
        "t_navy",
        shadow_l,
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(-58.0),
    ));

    // 4. Warm Ivory Wave-Filled Snow Caps on both peaks
    let mut wave_p = StitchParams::fill_default(10.0);
    wave_p.wave_amplitude_mm = 1.8;
    wave_p.wave_period_mm = 9.0;
    let snow_l = BezierPath::from_polyline(
        &[
            Point::new(-10.5, 25.5),
            Point::new(-19.5, 12.8),
            Point::new(-13.8, 15.2),
            Point::new(-10.2, 11.2),
            Point::new(-6.5, 14.8),
            Point::new(-1.8, 12.8),
        ],
        true,
    );
    let snow_r = BezierPath::from_polyline(
        &[
            Point::new(15.5, 16.5),
            Point::new(8.5, 7.2),
            Point::new(12.8, 9.2),
            Point::new(16.0, 6.2),
            Point::new(22.2, 7.2),
        ],
        true,
    );
    doc.objects.push(fill_obj(
        "snow_cap_l",
        "West Snow Cap (Wave Fill)",
        "t_ivory",
        snow_l,
        Vec::new(),
        FillPattern::Wave,
        wave_p.clone(),
    ));
    doc.objects.push(fill_obj(
        "snow_cap_r",
        "East Snow Cap (Wave Fill)",
        "t_ivory",
        snow_r,
        Vec::new(),
        FillPattern::Wave,
        wave_p,
    ));

    // 5. Lower forest meadow fill + 5 layered Pine Forest trees
    let meadow_arc = sample_arc(
        Point::new(0.0, 0.0),
        r_inner,
        r_inner,
        PI + 0.28,
        2.0 * PI - 0.28,
        28,
    );
    doc.objects.push(fill_obj(
        "alpine_meadow",
        "Pine Meadow Base",
        "t_forest",
        BezierPath::from_polyline(&meadow_arc, true),
        Vec::new(),
        FillPattern::TatamiStandard,
        StitchParams::fill_default(0.0),
    ));
    for (idx, &(px, py, sc)) in [
        (-24.0, -14.0, 0.62),
        (-13.0, -11.5, 0.78),
        (-1.5, -13.0, 0.72),
        (11.0, -11.0, 0.84),
        (23.5, -14.5, 0.64),
    ]
    .iter()
    .enumerate()
    {
        doc.objects.push(motif_obj(
            format!("pine_{idx}"),
            format!("Alpine Pine {}", idx + 1),
            "t_forest",
            "pine_tree",
            Point::new(px, py),
            sc,
            0.0,
            StitchParams::fill_default(90.0),
        ));
    }

    // 6. Crimson trail horizon line + brass merrowed outer patch border
    doc.objects.push(satin_obj(
        "crimson_horizon",
        "Crimson Trail Horizon Bar",
        "t_crimson",
        smooth_satin_rail(&[Point::new(-36.5, -10.5), Point::new(36.5, -10.5)], 2.2),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "merrow_border",
        "Brass Merrowed Outer Ring",
        "t_gold",
        satin_ring(Point::new(0.0, 0.0), 39.8, 3.8, 56),
        StitchParams::satin_default(),
    ));

    doc
}

// ===========================================================================
// 6. HONEYBEE PATCH (100×100 mm, CreamFelt — 7 hex cells + striped honeybee)
// ===========================================================================

pub(crate) fn honeybee_patch() -> TambourDocument {
    let mut doc = base_doc(
        "honeybee-patch",
        "Honeybee & Honeycomb Patch",
        "Seven interlocking golden honeycomb hexagons with textured honey fills and a finely detailed satin honeybee centered on top.",
        HoopSpec::hoop_100x100(),
        FabricType::CreamFelt,
    );

    let r = 13.0;
    let dx = r * 1.5;
    let dy = r * 3.0_f64.sqrt() * 0.5;
    let hex_centers = [
        Point::new(0.0, 0.0),
        Point::new(dx, dy),
        Point::new(dx, -dy),
        Point::new(0.0, 2.0 * dy),
        Point::new(0.0, -2.0 * dy),
        Point::new(-dx, dy),
        Point::new(-dx, -dy),
    ];

    // 1. Warm honey infill inside 3 alternating honeycomb cells
    let mut honey_fill = StitchParams::fill_default(30.0);
    honey_fill.density_mm = 0.54;
    honey_fill.underlay = vec![UnderlayKind::EdgeRun];
    for &idx in &[1usize, 4, 5] {
        let c = hex_centers[idx];
        doc.objects.push(fill_obj(
            format!("honey_cell_{idx}"),
            format!("Honey Cell Fill {}", idx + 1),
            "t_marigold",
            regular_polygon_path(c, r - 1.2, 6, 0.0),
            Vec::new(),
            FillPattern::TatamiBrick,
            honey_fill.clone(),
        ));
    }

    // 2. All 7 interlocking golden brass honeycomb walls
    for (idx, &c) in hex_centers.iter().enumerate() {
        doc.objects.push(run_obj(
            format!("hex_wall_{idx}"),
            format!("Honeycomb Hex Wall {}", idx + 1),
            "t_gold",
            regular_polygon_path(c, r, 6, 0.0),
            RunStyle::SatinBorder,
            2.0,
            StitchParams::satin_default(),
        ));
    }

    // 3. Detailed Honeybee centered at (0, 0), angled gently at -14 deg for life
    let tilt = (-14.0_f64).to_radians();
    let xf_p = |x: f64, y: f64| Point::new(x, y).rotate(tilt);
    let xf_pts = |pts: &[Point]| -> Vec<Point> { pts.iter().map(|p| p.rotate(tilt)).collect() };

    // Translucent ivory forewings & hindwings outlined in slim satin + slate interior veining
    for (side, sx) in [("l", -1.0), ("r", 1.0)] {
        let fore = sample_cubic(
            Point::new(sx * 2.5, 4.5),
            Point::new(sx * 25.0, 17.0),
            Point::new(sx * 28.0, -1.0),
            Point::new(sx * 3.5, -0.5),
            18,
        );
        let hind = sample_cubic(
            Point::new(sx * 2.8, -0.8),
            Point::new(sx * 19.5, -3.5),
            Point::new(sx * 17.0, -14.5),
            Point::new(sx * 3.0, -6.5),
            14,
        );
        doc.objects.push(satin_obj(
            format!("wing_fore_{side}"),
            format!("Honeybee Forewing ({side})"),
            "t_ivory",
            smooth_satin_rail(&xf_pts(&fore), 1.9),
            StitchParams::satin_default(),
        ));
        doc.objects.push(satin_obj(
            format!("wing_hind_{side}"),
            format!("Honeybee Hindwing ({side})"),
            "t_ivory",
            smooth_satin_rail(&xf_pts(&hind), 1.5),
            StitchParams::satin_default(),
        ));
        // Delicate wing veins in Storm Slate
        let vein1 = xf_pts(&[Point::new(sx * 4.0, 3.2), Point::new(sx * 20.5, 8.2)]);
        let vein2 = xf_pts(&[Point::new(sx * 4.2, 1.8), Point::new(sx * 21.0, 1.5)]);
        let vein3 = xf_pts(&[Point::new(sx * 4.0, -2.5), Point::new(sx * 14.5, -7.2)]);
        for (vi, v) in [vein1, vein2, vein3].iter().enumerate() {
            doc.objects.push(run_obj(
                format!("wing_vein_{side}_{vi}"),
                "Wing Vein Filigree",
                "t_slate",
                BezierPath::from_polyline(v, false),
                RunStyle::Single,
                0.5,
                StitchParams::run_default(),
            ));
        }
    }

    // Honeybee golden ochre abdomen stripes (alternating cleanly with espresso stripes!)
    for (idx, &(y, hw, w)) in [(-5.0, 7.6, 3.0), (-11.0, 7.4, 3.0), (-16.8, 5.2, 2.7)]
        .iter()
        .enumerate()
    {
        let arc = sample_quad(
            Point::new(-hw, y + 0.8),
            Point::new(0.0, y - 1.2),
            Point::new(hw, y + 0.8),
            10,
        );
        doc.objects.push(satin_obj(
            format!("bee_gold_band_{idx}"),
            format!("Abdomen Gold Stripe {}", idx + 1),
            "t_ochre",
            smooth_satin_rail(&xf_pts(&arc), w),
            StitchParams::satin_default(),
        ));
    }

    // Dark Espresso head, fuzzy thorax, alternating dark stripes, legs & curled antennae
    for (idx, &(y, hw, w)) in [
        (-2.2, 6.8, 2.8),
        (-8.0, 7.8, 2.9),
        (-14.0, 6.4, 2.8),
        (-19.5, 3.2, 2.4),
    ]
    .iter()
    .enumerate()
    {
        let arc = sample_quad(
            Point::new(-hw, y + 0.7),
            Point::new(0.0, y - 1.1),
            Point::new(hw, y + 0.7),
            10,
        );
        doc.objects.push(satin_obj(
            format!("bee_dark_band_{idx}"),
            format!("Abdomen Espresso Stripe {}", idx + 1),
            "t_espresso",
            smooth_satin_rail(&xf_pts(&arc), w),
            StitchParams::satin_default(),
        ));
    }
    doc.objects.push(fill_obj(
        "bee_thorax",
        "Honeybee Thorax",
        "t_espresso",
        xform_path(
            &BezierPath::ellipse(Point::new(0.0, 4.5), 6.2, 5.8),
            Point::new(0.0, 0.0),
            1.0,
            tilt,
        ),
        Vec::new(),
        FillPattern::Contour,
        StitchParams::fill_default(0.0),
    ));
    doc.objects.push(fill_obj(
        "bee_head",
        "Honeybee Head",
        "t_charcoal",
        xform_path(
            &BezierPath::ellipse(Point::new(0.0, 12.2), 4.4, 3.4),
            Point::new(0.0, 0.0),
            1.0,
            tilt,
        ),
        Vec::new(),
        FillPattern::Contour,
        StitchParams::fill_default(0.0),
    ));
    for (side, sx) in [("l", -1.0), ("r", 1.0)] {
        let ant = sample_quad(
            xf_p(sx * 1.6, 14.8),
            xf_p(sx * 4.5, 20.5),
            xf_p(sx * 9.0, 21.8),
            10,
        );
        doc.objects.push(run_obj(
            format!("bee_ant_{side}"),
            format!("Honeybee Antenna ({side})"),
            "t_charcoal",
            BezierPath::from_polyline(&ant, false),
            RunStyle::TripleBean,
            0.9,
            StitchParams::run_default(),
        ));
        let leg = xf_pts(&[
            Point::new(sx * 5.2, 7.8),
            Point::new(sx * 10.2, 11.2),
            Point::new(sx * 13.0, 15.2),
        ]);
        doc.objects.push(run_obj(
            format!("bee_leg_{side}"),
            format!("Honeybee Foreleg ({side})"),
            "t_charcoal",
            BezierPath::from_polyline(&leg, false),
            RunStyle::TripleBean,
            0.8,
            StitchParams::run_default(),
        ));
    }

    doc
}

// ===========================================================================
// 7. KOI MEDALLION (150 mm Round Tambour, RawLinen — Ripple water + S-curved Koi)
// ===========================================================================

pub(crate) fn koi_medallion() -> TambourDocument {
    let mut doc = base_doc(
        "koi-medallion",
        "Koi Pond Medallion",
        "Japanese Kohaku koi swimming through deep indigo ripple-stitched water waves inside a 150 mm round beechwood tambour hoop.",
        HoopSpec::hoop_150_round(),
        FabricType::RawLinen,
    );

    // 1. Deep Indigo Ripple-stitched circular pond water
    let mut water_p = StitchParams::fill_default(0.0);
    water_p.density_mm = 0.56;
    water_p.underlay = vec![UnderlayKind::EdgeRun];
    doc.objects.push(fill_obj(
        "pond_water",
        "Indigo Ripple Pond Water",
        "t_navy",
        BezierPath::circle(Point::new(0.0, 0.0), 57.5),
        Vec::new(),
        FillPattern::Ripple,
        water_p,
    ));

    // 2. Storm Slate water wave crests + outer satin border ring
    doc.objects.push(satin_obj(
        "medallion_ring",
        "Slate Tambour Border Ring",
        "t_slate",
        satin_ring(Point::new(0.0, 0.0), 59.5, 3.2, 64),
        StitchParams::satin_default(),
    ));
    let waves = [
        sample_arc(Point::new(-6.0, 4.0), 46.0, 44.0, 0.55 * PI, 1.05 * PI, 18),
        sample_arc(Point::new(8.0, -4.0), 44.0, 42.0, -0.45 * PI, 0.12 * PI, 18),
        sample_arc(Point::new(0.0, 0.0), 34.0, 34.0, 1.15 * PI, 1.52 * PI, 14),
        sample_arc(Point::new(0.0, 0.0), 49.0, 49.0, 0.18 * PI, 0.48 * PI, 14),
    ];
    for (idx, w) in waves.iter().enumerate() {
        doc.objects.push(run_obj(
            format!("water_crest_{idx}"),
            format!("Silver Water Ripple {}", idx + 1),
            "t_slate",
            BezierPath::from_polyline(w, false),
            RunStyle::TripleBean,
            1.1,
            StitchParams::run_default(),
        ));
    }

    // 3. Two botanical lily pads floating in opposite pond corners
    for (tag, cx, cy, notch_a) in [
        ("lily_nw", -33.0, 29.0, -0.35),
        ("lily_se", 34.0, -28.0, 2.75),
    ] {
        let mut pad_pts = sample_arc(
            Point::new(cx, cy),
            12.0,
            11.0,
            notch_a + 0.25,
            notch_a + 2.0 * PI - 0.25,
            22,
        );
        pad_pts.push(Point::new(cx, cy));
        doc.objects.push(fill_obj(
            tag,
            "Floating Lily Pad",
            "t_forest",
            BezierPath::from_polyline(&pad_pts, true),
            Vec::new(),
            FillPattern::Contour,
            StitchParams::fill_default(0.0),
        ));
        doc.objects.push(run_obj(
            format!("{tag}_rim"),
            "Lily Pad Highlight Vein",
            "t_sage",
            BezierPath::from_polyline(
                &[
                    Point::new(cx, cy),
                    Point::new(
                        cx + 9.0 * (notch_a + PI).cos(),
                        cy + 9.0 * (notch_a + PI).sin(),
                    ),
                ],
                false,
            ),
            RunStyle::Single,
            0.6,
            StitchParams::run_default(),
        ));
    }

    // 4. S-Curved Swimming Koi Fish (Kohaku Vermilion + Pearlescent Ivory!)
    // Spine flows from tail (-24, -34) -> lower bend (-14, -12) -> shoulders (4, 8) -> nose (18, 32)
    let spine = sample_cubic(
        Point::new(-22.0, -28.0),
        Point::new(-18.0, -2.0),
        Point::new(14.0, 2.0),
        Point::new(18.0, 32.0),
        28,
    );
    let body_w: Vec<f64> = (0..spine.len())
        .map(|i| {
            let t = i as f64 / (spine.len() - 1) as f64;
            // Slender tail peduncle (t=0 -> 4.5mm), plump belly/shoulders (t=0.68 -> 17.5mm), rounded nose (t=1 -> 6.0mm)
            let bell = (PI * t.powf(0.72)).sin();
            (3.8 + 13.8 * bell).clamp(3.2, 17.6)
        })
        .collect();

    // Sweeping translucent ivory pectoral & ventral fins (stitched beneath body!)
    let pec_l = sample_cubic(
        Point::new(2.0, 12.0),
        Point::new(-15.0, 18.0),
        Point::new(-21.0, 5.0),
        Point::new(-10.0, -2.0),
        14,
    );
    let pec_r = sample_cubic(
        Point::new(14.0, 8.0),
        Point::new(32.0, 6.0),
        Point::new(32.0, -8.0),
        Point::new(18.0, -10.0),
        14,
    );
    let fin_w: Vec<f64> = (0..pec_l.len())
        .map(|i| {
            let t = i as f64 / (pec_l.len() - 1) as f64;
            (5.4 * (PI * t).sin()).max(1.2)
        })
        .collect();
    doc.objects.push(satin_obj(
        "koi_fin_l",
        "Koi Left Pectoral Fin",
        "t_ivory",
        tapered_satin_rail(&pec_l, &fin_w, true),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "koi_fin_r",
        "Koi Right Pectoral Fin",
        "t_ivory",
        tapered_satin_rail(&pec_r, &fin_w, true),
        StitchParams::satin_default(),
    ));

    // Flowing split caudal tail fin (two gracefully swept lobes)
    let tail_l = sample_cubic(
        Point::new(-22.0, -28.0),
        Point::new(-33.0, -33.0),
        Point::new(-38.0, -44.0),
        Point::new(-27.0, -49.0),
        14,
    );
    let tail_r = sample_cubic(
        Point::new(-22.0, -28.0),
        Point::new(-19.0, -40.0),
        Point::new(-14.0, -49.0),
        Point::new(-5.0, -45.0),
        14,
    );
    let tail_w: Vec<f64> = (0..tail_l.len())
        .map(|i| {
            let t = i as f64 / (tail_l.len() - 1) as f64;
            (5.8 * (PI * t.powf(0.85)).sin()).max(1.0)
        })
        .collect();
    doc.objects.push(satin_obj(
        "koi_tail_l",
        "Koi Tail Fin Upper Lobe",
        "t_ivory",
        tapered_satin_rail(&tail_l, &tail_w, true),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "koi_tail_r",
        "Koi Tail Fin Lower Lobe",
        "t_ivory",
        tapered_satin_rail(&tail_r, &tail_w, true),
        StitchParams::satin_default(),
    ));

    // Full pearlescent ivory koi body base
    let mut koi_body_p = StitchParams::satin_default();
    koi_body_p.auto_split_mm = 7.0;
    doc.objects.push(satin_obj(
        "koi_body_ivory",
        "Koi Pearlescent Ivory Body",
        "t_ivory",
        tapered_satin_rail(&spine, &body_w, true),
        koi_body_p.clone(),
    ));

    // Calico Kohaku Vermilion saddle patches stitched cleanly along head & torso bands
    let head_spot = &spine[18..=26];
    let head_w: Vec<f64> = body_w[18..=26].iter().map(|w| w * 0.84).collect();
    let mid_spot = &spine[6..=15];
    let mid_w: Vec<f64> = body_w[6..=15].iter().map(|w| w * 0.86).collect();
    doc.objects.push(satin_obj(
        "koi_kohaku_head",
        "Koi Vermilion Head Crown",
        "t_coral",
        tapered_satin_rail(head_spot, &head_w, true),
        koi_body_p.clone(),
    ));
    doc.objects.push(satin_obj(
        "koi_kohaku_saddle",
        "Koi Vermilion Back Saddle",
        "t_coral",
        tapered_satin_rail(mid_spot, &mid_w, true),
        koi_body_p,
    ));
    // Dorsal crest ribbon
    doc.objects.push(satin_obj(
        "koi_dorsal",
        "Koi Dorsal Crest",
        "t_gold",
        tapered_satin_rail(&spine[8..=20], &[2.2; 13], true),
        StitchParams::satin_default(),
    ));
    // Whisker barbels & dark glossy eyes
    let barbel_l = sample_quad(
        Point::new(15.5, 31.0),
        Point::new(11.0, 36.5),
        Point::new(6.0, 38.0),
        8,
    );
    let barbel_r = sample_quad(
        Point::new(20.5, 30.0),
        Point::new(26.0, 34.5),
        Point::new(29.5, 33.5),
        8,
    );
    doc.objects.push(run_obj(
        "koi_barbel_l",
        "Koi Left Barbel",
        "t_coral",
        BezierPath::from_polyline(&barbel_l, false),
        RunStyle::TripleBean,
        0.8,
        StitchParams::run_default(),
    ));
    doc.objects.push(run_obj(
        "koi_barbel_r",
        "Koi Right Barbel",
        "t_coral",
        BezierPath::from_polyline(&barbel_r, false),
        RunStyle::TripleBean,
        0.8,
        StitchParams::run_default(),
    ));
    doc.objects.push(satin_obj(
        "koi_eye_l",
        "Koi Left Eye",
        "t_charcoal",
        smooth_satin_rail(&[Point::new(12.2, 26.8), Point::new(14.0, 27.6)], 2.1),
        StitchParams::satin_default(),
    ));
    doc.objects.push(satin_obj(
        "koi_eye_r",
        "Koi Right Eye",
        "t_charcoal",
        smooth_satin_rail(&[Point::new(20.8, 25.0), Point::new(22.6, 25.8)], 2.1),
        StitchParams::satin_default(),
    ));

    doc
}

// ===========================================================================
// 8. ART DECO MONOGRAM (130×180 mm, DarkVelvet — Crest Monogram E·M·H + fans)
// ===========================================================================

pub(crate) fn art_deco_monogram() -> TambourDocument {
    let mut doc = base_doc(
        "art-deco-monogram",
        "Art Deco Heirloom Monogram",
        "Luminous brass gold Crest Monogram (E·M·H) framed in concentric stepped Art Deco satin diamonds and twin sunburst fan finials on dark velvet.",
        HoopSpec::hoop_130x180(),
        FabricType::DarkVelvet,
    );

    // 1. Raw Brass Gold: concentric Art Deco diamond frame + top/bottom sunburst fans + monogram
    let outer = [
        Point::new(0.0, 74.0),
        Point::new(54.0, 0.0),
        Point::new(0.0, -74.0),
        Point::new(-54.0, 0.0),
    ];
    let inner = [
        Point::new(0.0, 62.0),
        Point::new(45.0, 0.0),
        Point::new(0.0, -62.0),
        Point::new(-45.0, 0.0),
    ];
    for i in 0..4 {
        doc.objects.push(satin_obj(
            format!("deco_outer_{i}"),
            format!("Outer Deco Diamond Rail {}", i + 1),
            "t_gold",
            smooth_satin_rail(&[outer[i], outer[(i + 1) % 4]], 3.0),
            StitchParams::satin_default(),
        ));
        doc.objects.push(satin_obj(
            format!("deco_inner_{i}"),
            format!("Inner Deco Diamond Rail {}", i + 1),
            "t_ochre",
            smooth_satin_rail(&[inner[i], inner[(i + 1) % 4]], 1.8),
            StitchParams::satin_default(),
        ));
    }

    // Stepped Art Deco horizontal side brackets on left & right vertices
    for (tag, sx) in [("l", -1.0), ("r", 1.0)] {
        doc.objects.push(satin_obj(
            format!("bracket_top_{tag}"),
            "Art Deco Corner Step",
            "t_ochre",
            smooth_satin_rail(
                &[Point::new(sx * 48.0, 7.5), Point::new(sx * 57.5, 0.0)],
                2.0,
            ),
            StitchParams::satin_default(),
        ));
        doc.objects.push(satin_obj(
            format!("bracket_bot_{tag}"),
            "Art Deco Corner Step",
            "t_ochre",
            smooth_satin_rail(
                &[Point::new(sx * 57.5, 0.0), Point::new(sx * 48.0, -7.5)],
                2.0,
            ),
            StitchParams::satin_default(),
        ));
    }

    // Top & bottom Art Deco sunburst fans
    doc.objects.push(motif_obj(
        "deco_fan_top",
        "Top Art Deco Fan Finial",
        "t_gold",
        "art_deco_fan",
        Point::new(0.0, 56.0),
        1.1,
        0.0,
        StitchParams::satin_default(),
    ));
    doc.objects.push(motif_obj(
        "deco_fan_bot",
        "Bottom Art Deco Fan Finial",
        "t_gold",
        "art_deco_fan",
        Point::new(0.0, -56.0),
        1.1,
        180.0,
        StitchParams::satin_default(),
    ));

    // Hero Crest Monogram E·M·H (sized cleanly inside the inner diamond with wide margins)
    doc.objects.push(text_obj(
        "heirloom_monogram",
        "Heirloom Monogram E·M·H",
        "t_gold",
        "E·M·H",
        "crest_monogram",
        19.0,
        1.0,
        TextEnvelope::Straight,
        Point::new(0.0, 2.0),
        0.0,
        TextStitchMode::Satin,
        StitchParams::satin_default(),
    ));

    // 2. Warm Ivory fine geometric pinstripes & Belfast subtitle
    let mid_diamond: Vec<Point> = outer.iter().map(|p| p.scale(0.91)).collect();
    doc.objects.push(run_obj(
        "ivory_pinstripe",
        "Ivory Hairline Diamond",
        "t_ivory",
        BezierPath::from_polyline(&mid_diamond, true),
        RunStyle::TripleBean,
        0.8,
        StitchParams::run_default(),
    ));
    doc.objects.push(text_obj(
        "deco_caption",
        "BELFAST Micro Caption",
        "t_ivory",
        "BELFAST",
        "micro_run",
        5.2,
        1.2,
        TextEnvelope::Straight,
        Point::new(0.0, -26.0),
        0.0,
        TextStitchMode::TripleBean,
        StitchParams::run_default(),
    ));

    doc
}

// ===========================================================================
// 9. WILDFLOWER WREATH (150 mm Round Tambour, RawLinen — poppies, daisies, Script)
// ===========================================================================

pub(crate) fn wildflower_wreath() -> TambourDocument {
    let mut doc = base_doc(
        "wildflower-wreath",
        "Meadow Wildflower Wreath",
        "Circular botanical sage wreath adorned with six crimson poppies, six chamomile daisies, lavender buds, and Tambour Script 'Bloom' centered inside.",
        HoopSpec::hoop_150_round(),
        FabricType::RawLinen,
    );

    let wreath_r = 45.0;

    // 1. Botanical Sage & Pine Forest intertwined circular vine + 18 radial botanical leaves
    let vine1: Vec<Point> = (0..=72)
        .map(|i| {
            let a = 2.0 * PI * (i as f64) / 72.0;
            let r = wreath_r + 1.8 * (6.0 * a).sin();
            Point::new(r * a.cos(), r * a.sin())
        })
        .collect();
    let vine2: Vec<Point> = (0..=72)
        .map(|i| {
            let a = 2.0 * PI * (i as f64) / 72.0;
            let r = wreath_r - 1.8 * (6.0 * a).sin();
            Point::new(r * a.cos(), r * a.sin())
        })
        .collect();
    doc.objects.push(run_obj(
        "wreath_vine_outer",
        "Outer Sage Vine Stem",
        "t_sage",
        BezierPath::from_polyline(&vine1, true),
        RunStyle::StemStitch,
        1.6,
        StitchParams::run_default(),
    ));
    doc.objects.push(run_obj(
        "wreath_vine_inner",
        "Inner Forest Vine Stem",
        "t_forest",
        BezierPath::from_polyline(&vine2, true),
        RunStyle::StemStitch,
        1.4,
        StitchParams::run_default(),
    ));
    let mut sage_leaves = Vec::new();
    let mut forest_leaves = Vec::new();
    for i in 0..18 {
        let a = 2.0 * PI * (i as f64) / 18.0 + 0.14;
        let base = Point::new(wreath_r * a.cos(), wreath_r * a.sin());
        let outward = if i % 2 == 0 { 1.0 } else { -1.0 };
        let rad = Point::new(a.cos(), a.sin());
        let tan = Point::new(-a.sin(), a.cos());
        let tip = base.add(tan.scale(6.8)).add(rad.scale(outward * 6.5));
        let is_sage = i % 2 == 0;
        let obj = satin_obj(
            format!("wreath_leaf_{i}"),
            format!("Wreath Botanical Leaf {}", i + 1),
            if is_sage { "t_sage" } else { "t_forest" },
            petal_rail(base, tip, 2.7, outward * 0.9),
            StitchParams::satin_default(),
        );
        if is_sage {
            sage_leaves.push(obj);
        } else {
            forest_leaves.push(obj);
        }
    }
    doc.objects.extend(sage_leaves);
    doc.objects.extend(forest_leaves);

    // 2. Six crimson meadow poppies grouped cleanly by color stop (crimson petals -> coral highlights -> charcoal centers)
    let mut crimson_petals = Vec::new();
    let mut coral_petals = Vec::new();
    let mut poppy_centers = Vec::new();
    for i in 0..6 {
        let a = (i as f64) * PI / 3.0;
        let cx = (wreath_r + 1.5) * a.cos();
        let cy = (wreath_r + 1.5) * a.sin();
        for p in 0..5 {
            let pa = a + 2.0 * PI * (p as f64) / 5.0;
            let p_base = Point::new(cx + 1.5 * pa.cos(), cy + 1.5 * pa.sin());
            let p_tip = Point::new(cx + 9.2 * pa.cos(), cy + 9.2 * pa.sin());
            let is_coral = (i + p) % 3 == 0;
            let obj = satin_obj(
                format!("poppy_{i}_p{p}"),
                format!("Poppy {} Petal {}", i + 1, p + 1),
                if is_coral { "t_coral" } else { "t_crimson" },
                petal_rail(p_base, p_tip, 4.6, 0.4),
                StitchParams::satin_default(),
            );
            if is_coral {
                coral_petals.push(obj);
            } else {
                crimson_petals.push(obj);
            }
        }
        poppy_centers.push(satin_obj(
            format!("poppy_{i}_center"),
            format!("Poppy {} Stamen Center", i + 1),
            "t_charcoal",
            satin_ring(Point::new(cx, cy), 1.6, 2.2, 16),
            StitchParams::satin_default(),
        ));
    }
    doc.objects.extend(crimson_petals);
    doc.objects.extend(coral_petals);
    doc.objects.extend(poppy_centers);

    // 3. Six warm-ivory chamomile daisies grouped cleanly by color stop (ivory petals -> ochre centers)
    let mut daisy_petals = Vec::new();
    let mut daisy_centers = Vec::new();
    for i in 0..6 {
        let a = PI / 6.0 + (i as f64) * PI / 3.0;
        let cx = (wreath_r - 1.0) * a.cos();
        let cy = (wreath_r - 1.0) * a.sin();
        for p in 0..8 {
            let pa = a + 2.0 * PI * (p as f64) / 8.0;
            let p_base = Point::new(cx + 1.8 * pa.cos(), cy + 1.8 * pa.sin());
            let p_tip = Point::new(cx + 7.6 * pa.cos(), cy + 7.6 * pa.sin());
            daisy_petals.push(satin_obj(
                format!("daisy_{i}_p{p}"),
                format!("Chamomile {} Petal {}", i + 1, p + 1),
                "t_ivory",
                petal_rail(p_base, p_tip, 2.2, 0.0),
                StitchParams::satin_default(),
            ));
        }
        daisy_centers.push(satin_obj(
            format!("daisy_{i}_center"),
            format!("Chamomile {} Ochre Button", i + 1),
            "t_ochre",
            satin_ring(Point::new(cx, cy), 1.6, 2.1, 16),
            StitchParams::satin_default(),
        ));
    }
    doc.objects.extend(daisy_petals);
    doc.objects.extend(daisy_centers);

    // 4. Six dainty lavender accent sprigs tucked around outer rim
    for i in 0..6 {
        let a = PI / 12.0 + (i as f64) * PI / 3.0;
        let base = Point::new((wreath_r + 3.0) * a.cos(), (wreath_r + 3.0) * a.sin());
        let dir = Point::new(a.cos(), a.sin());
        let perp = dir.perp();
        for (k, side) in [-1.0_f64, 0.0, 1.0].iter().enumerate() {
            let tip = base
                .add(dir.scale(7.5 + (1.0 - side.abs()) * 2.5))
                .add(perp.scale(*side * 3.5));
            doc.objects.push(satin_obj(
                format!("lav_bud_{i}_{k}"),
                "Wreath Lavender Bud",
                "t_lavender",
                petal_rail(base, tip, 2.0, 0.0),
                StitchParams::satin_default(),
            ));
        }
    }

    // 5. Flowing Tambour Script "Bloom" centered cleanly inside the meadow wreath
    doc.objects.push(text_obj(
        "wreath_script",
        "Tambour Script 'Bloom'",
        "t_espresso",
        "Bloom",
        "tambour_script",
        17.5,
        0.4,
        TextEnvelope::Straight,
        Point::new(-1.0, 1.0),
        0.0,
        TextStitchMode::Satin,
        StitchParams::satin_default(),
    ));

    doc
}
