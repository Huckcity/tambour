//! Parametric decorative embroidery motifs, frames, Sashiko tiles, and curved motif runs.
//!
//! All 38 motifs are centered at `(0, 0)` at their natural `default_size_mm`, built from
//! crisp satin columns, tapered botanical petals, fills, and Sashiko/stem running stitches,
//! then scaled, rotated, and translated cleanly in `expand_motif`.

use std::f64::consts::PI;

use tambour_model::*;

use crate::geom_util::*;

/// Return metadata for all 38 built-in decorative motifs and frames.
pub fn list_motifs() -> Vec<MotifInfo> {
    vec![
        // Botanical (12)
        mi("lavender_stem", "Lavender Stem", "Botanical", 28.0),
        mi("laurel_branch_l", "Laurel Branch (Left)", "Botanical", 34.0),
        mi(
            "laurel_branch_r",
            "Laurel Branch (Right)",
            "Botanical",
            34.0,
        ),
        mi("daisy_bloom", "Chamomile Daisy", "Botanical", 18.0),
        mi("poppy_flower", "Meadow Poppy", "Botanical", 20.0),
        mi("oak_leaf", "Woodland Oak Leaf", "Botanical", 24.0),
        mi("maple_leaf", "Autumn Maple Leaf", "Botanical", 26.0),
        mi("pine_tree", "Alpine Pine Tree", "Botanical", 24.0),
        mi("fern_frond", "Botanical Fern Frond", "Botanical", 30.0),
        mi("rose_bud", "Heirloom Rose Bud", "Botanical", 20.0),
        mi("olive_sprig", "Olive Sprig", "Botanical", 28.0),
        mi("clover_leaf", "Four-Leaf Clover", "Botanical", 18.0),
        // Heraldic (4)
        mi("crown_mini", "Atelier Crown", "Heraldic", 18.0),
        mi("anchor_mini", "Maritime Anchor", "Heraldic", 22.0),
        mi("compass_rose", "Mariner Compass Rose", "Heraldic", 26.0),
        mi("fleur_de_lis", "Fleur-de-Lis", "Heraldic", 24.0),
        // Frames (4)
        mi("shield_frame", "Varsity Shield Frame", "Frames", 40.0),
        mi("banner_ribbon", "Scroll Banner Ribbon", "Frames", 46.0),
        mi("crest_oval", "Heirloom Crest Oval", "Frames", 42.0),
        mi("diamond_frame", "Art Deco Diamond Frame", "Frames", 40.0),
        // Geometric (8)
        mi("star_8", "Eight-Point Star", "Geometric", 16.0),
        mi("star_5", "Five-Point Star", "Geometric", 16.0),
        mi("hex_honeycomb", "Hex Honeycomb Trio", "Geometric", 26.0),
        mi("celtic_knot", "Celtic Triquetra Knot", "Geometric", 26.0),
        mi("chevron_band", "Chevron Trim Band", "Geometric", 24.0),
        mi("scallop_arch", "Scallop Lace Arch", "Geometric", 24.0),
        mi("art_deco_fan", "Art Deco Fan", "Geometric", 24.0),
        mi("sunburst", "Twelve-Ray Sunburst", "Geometric", 24.0),
        // Sashiko (4)
        mi("asanoha_tile", "Asanoha Hemp-Leaf Tile", "Sashiko", 28.0),
        mi("seigaiha_wave", "Seigaiha Wave Fan", "Sashiko", 26.0),
        mi(
            "shippo_circle",
            "Shippo Interlocking Rings",
            "Sashiko",
            26.0,
        ),
        mi("kaki_no_hana", "Kaki-no-Hana Persimmon", "Sashiko", 24.0),
        // Craft & Icons (6)
        mi("honeybee", "Atelier Honeybee", "Craft", 22.0),
        mi("coffee_bean", "Espresso Coffee Bean", "Craft", 14.0),
        mi("needle_thread", "Tambour Needle & Thread", "Craft", 26.0),
        mi("heart_satin", "Puffed Satin Heart", "Craft", 18.0),
        mi("paw_print", "Woodland Paw Print", "Craft", 18.0),
        mi("butterfly", "Meadow Butterfly", "Craft", 24.0),
    ]
}

fn mi(id: &str, name: &str, category: &str, default_size_mm: f64) -> MotifInfo {
    MotifInfo {
        id: id.into(),
        name: name.into(),
        category: category.into(),
        default_size_mm,
    }
}

/// Primitive piece emitted internally by a motif generator before final transform.
enum MotifPiece {
    Satin(SatinRail),
    Run {
        path: BezierPath,
        style: RunStyle,
        width_mm: f64,
    },
    Fill {
        outer: BezierPath,
        holes: Vec<BezierPath>,
        pattern: FillPattern,
        angle_deg: f64,
    },
}

fn mp_satin(rail: SatinRail) -> MotifPiece {
    MotifPiece::Satin(rail)
}

fn mp_run(pts: &[Point], closed: bool, style: RunStyle, width_mm: f64) -> MotifPiece {
    MotifPiece::Run {
        path: BezierPath::from_polyline(pts, closed),
        style,
        width_mm,
    }
}

fn mp_run_path(path: BezierPath, style: RunStyle, width_mm: f64) -> MotifPiece {
    MotifPiece::Run {
        path,
        style,
        width_mm,
    }
}

fn mp_fill(outer: BezierPath, pattern: FillPattern, angle_deg: f64) -> MotifPiece {
    MotifPiece::Fill {
        outer,
        holes: Vec::new(),
        pattern,
        angle_deg,
    }
}

/// Expand a `Motif` `StitchObject` into concrete `Satin`, `Run`, and `Fill` objects.
pub fn expand_motif(obj: &StitchObject) -> Vec<StitchObject> {
    let ObjectGeometry::Motif {
        motif_id,
        origin,
        scale,
        rotation_deg,
    } = &obj.geometry
    else {
        return Vec::new();
    };

    let s = scale.abs().clamp(0.15, 10.0);
    let rot = rotation_deg.to_radians();
    let pieces = build_motif_pieces(motif_id);

    pieces
        .into_iter()
        .enumerate()
        .map(|(idx, piece)| {
            let mut params = obj.params.clone();
            let geometry = match piece {
                MotifPiece::Satin(rail) => ObjectGeometry::Satin {
                    rail: xform_rail(&rail, *origin, s, rot),
                },
                MotifPiece::Run {
                    path,
                    style,
                    width_mm,
                } => {
                    params.underlay.clear();
                    params.pull_comp_mm = 0.0;
                    ObjectGeometry::Run {
                        path: xform_path(&path, *origin, s, rot),
                        style,
                        width_mm: (width_mm * s).clamp(0.4, 6.0),
                    }
                }
                MotifPiece::Fill {
                    outer,
                    holes,
                    pattern,
                    angle_deg,
                } => {
                    params.angle_deg = angle_deg + rotation_deg;
                    ObjectGeometry::Fill {
                        outer: xform_path(&outer, *origin, s, rot),
                        holes: holes
                            .iter()
                            .map(|h| xform_path(h, *origin, s, rot))
                            .collect(),
                        pattern,
                    }
                }
            };
            StitchObject {
                id: format!("{}_m{idx}", obj.id),
                name: obj.name.clone(),
                thread_id: obj.thread_id.clone(),
                visible: obj.visible,
                locked: obj.locked,
                group: Some(obj.id.clone()),
                geometry,
                params,
            }
        })
        .collect()
}

fn build_motif_pieces(motif_id: &str) -> Vec<MotifPiece> {
    match motif_id.trim().to_ascii_lowercase().as_str() {
        "lavender_stem" => motif_lavender_stem(),
        "laurel_branch_l" => motif_laurel_branch(false),
        "laurel_branch_r" => motif_laurel_branch(true),
        "daisy_bloom" => motif_daisy_bloom(),
        "poppy_flower" => motif_poppy_flower(),
        "oak_leaf" => motif_oak_leaf(),
        "maple_leaf" => motif_maple_leaf(),
        "pine_tree" => motif_pine_tree(),
        "fern_frond" => motif_fern_frond(),
        "rose_bud" => motif_rose_bud(),
        "olive_sprig" => motif_olive_sprig(),
        "clover_leaf" => motif_clover_leaf(),
        "crown_mini" => motif_crown_mini(),
        "shield_frame" => motif_shield_frame(),
        "banner_ribbon" => motif_banner_ribbon(),
        "anchor_mini" => motif_anchor_mini(),
        "compass_rose" => motif_compass_rose(),
        "fleur_de_lis" => motif_fleur_de_lis(),
        "crest_oval" => motif_crest_oval(),
        "diamond_frame" => motif_diamond_frame(),
        "star_8" => motif_star_n(8, 8.0, 2.2),
        "star_5" => motif_star_n(5, 8.2, 2.6),
        "hex_honeycomb" => motif_hex_honeycomb(),
        "celtic_knot" => motif_celtic_knot(),
        "chevron_band" => motif_chevron_band(),
        "scallop_arch" => motif_scallop_arch(),
        "art_deco_fan" => motif_art_deco_fan(),
        "sunburst" => motif_sunburst(),
        "asanoha_tile" => motif_asanoha_tile(),
        "seigaiha_wave" => motif_seigaiha_wave(),
        "shippo_circle" => motif_shippo_circle(),
        "kaki_no_hana" => motif_kaki_no_hana(),
        "honeybee" => motif_honeybee(),
        "coffee_bean" => motif_coffee_bean(),
        "needle_thread" => motif_needle_thread(),
        "heart_satin" => motif_heart_satin(),
        "paw_print" => motif_paw_print(),
        "butterfly" => motif_butterfly(),
        _ => motif_star_n(8, 8.0, 2.2),
    }
}

// ===========================================================================
// BOTANICAL MOTIFS (12)
// ===========================================================================

fn motif_lavender_stem() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    let stem = sample_cubic(
        Point::new(-2.0, -14.0),
        Point::new(-0.5, -5.0),
        Point::new(1.5, 4.0),
        Point::new(0.5, 13.0),
        14,
    );
    out.push(mp_run(&stem, false, RunStyle::StemStitch, 1.3));
    // Two lower lanceolate leaves
    out.push(mp_satin(petal_rail(
        Point::new(-1.0, -8.5),
        Point::new(-6.2, -2.0),
        2.0,
        1.1,
    )));
    out.push(mp_satin(petal_rail(
        Point::new(-0.2, -7.5),
        Point::new(5.8, -1.5),
        2.0,
        -1.1,
    )));
    // 7 clustered angled satin florets ascending the spike
    let florets = [
        (Point::new(0.5, 1.5), Point::new(-3.2, 4.5), 2.3),
        (Point::new(0.8, 2.0), Point::new(4.4, 5.2), 2.3),
        (Point::new(0.9, 4.8), Point::new(-2.8, 8.0), 2.2),
        (Point::new(1.1, 5.4), Point::new(4.4, 8.5), 2.2),
        (Point::new(0.9, 8.2), Point::new(-2.2, 11.2), 2.0),
        (Point::new(0.9, 8.6), Point::new(3.8, 11.4), 2.0),
        (Point::new(0.6, 10.6), Point::new(0.6, 14.4), 2.1),
    ];
    for (base, tip, w) in florets {
        out.push(mp_satin(petal_rail(base, tip, w, 0.35)));
    }
    out
}

fn motif_laurel_branch(mirror_x: bool) -> Vec<MotifPiece> {
    let sx = if mirror_x { -1.0 } else { 1.0 };
    let pt = |x: f64, y: f64| Point::new(x * sx, y);
    let mut out = Vec::new();
    // Graceful C-curved laurel stem
    let spine = sample_cubic(
        pt(6.0, -16.0),
        pt(-6.5, -8.5),
        pt(-8.0, 6.0),
        pt(2.5, 16.0),
        18,
    );
    out.push(mp_run(&spine, false, RunStyle::StemStitch, 1.4));

    // Paired outer/inner tapered laurel leaves along the arc
    let cum = cumulative_lengths(&spine);
    let total = *cum.last().unwrap_or(&1.0);
    for i in 1..=6 {
        let s = total * (i as f64 / 7.2);
        let (pos, tan) = sample_polyline_at(&spine, &cum, s);
        let perp = tan.perp();
        let leaf_len = 6.2 - (i as f64 - 3.0).abs() * 0.45;
        let out_dir = tan.scale(0.68).add(perp.scale(0.73 * sx)).normalize();
        let in_dir = tan.scale(0.72).sub(perp.scale(0.69 * sx)).normalize();
        out.push(mp_satin(petal_rail(
            pos,
            pos.add(out_dir.scale(leaf_len)),
            2.3,
            0.6 * sx,
        )));
        out.push(mp_satin(petal_rail(
            pos,
            pos.add(in_dir.scale(leaf_len * 0.92)),
            2.2,
            -0.55 * sx,
        )));
    }
    // Apical tip leaf
    let tip_base = *spine.last().unwrap_or(&pt(2.5, 16.0));
    out.push(mp_satin(petal_rail(
        tip_base,
        tip_base.add(pt(3.8, 3.4)),
        2.1,
        0.3 * sx,
    )));
    out
}

fn motif_daisy_bloom() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    let petals = 10;
    for i in 0..petals {
        let a = 2.0 * PI * (i as f64) / (petals as f64);
        let base = Point::new(2.2 * a.cos(), 2.2 * a.sin());
        let tip = Point::new(8.8 * a.cos(), 8.8 * a.sin());
        out.push(mp_satin(petal_rail(base, tip, 2.35, 0.0)));
    }
    out.push(mp_satin(satin_ring(Point::new(0.0, 0.0), 1.6, 2.2, 18)));
    out
}

fn motif_poppy_flower() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    for i in 0..5 {
        let a = PI * 0.5 + 2.0 * PI * (i as f64) / 5.0;
        let dir = Point::new(a.cos(), a.sin());
        let perp = dir.perp();
        let p0 = dir.scale(2.0);
        let p1 = dir.scale(7.6).add(perp.scale(4.6));
        let p2 = dir.scale(10.0);
        let p3 = dir.scale(7.6).sub(perp.scale(4.6));
        let outer = smooth_closed_path(&[p0, p1, p2, p3], 6);
        out.push(mp_fill(outer, FillPattern::TatamiStandard, a.to_degrees()));
    }
    // Dark stamen cross & center dot
    out.push(mp_satin(satin_ring(Point::new(0.0, 0.0), 2.1, 1.8, 16)));
    for i in 0..6 {
        let a = PI * (i as f64) / 3.0;
        out.push(mp_run(
            &[
                Point::new(0.0, 0.0),
                Point::new(3.8 * a.cos(), 3.8 * a.sin()),
            ],
            false,
            RunStyle::Single,
            0.5,
        ));
    }
    out
}

fn motif_oak_leaf() -> Vec<MotifPiece> {
    let ctrl = [
        Point::new(0.0, -10.5),
        Point::new(4.2, -8.5),
        Point::new(6.8, -5.5),
        Point::new(4.2, -3.5),
        Point::new(8.4, -0.5),
        Point::new(5.2, 2.2),
        Point::new(7.4, 6.0),
        Point::new(3.8, 8.0),
        Point::new(0.0, 11.8),
        Point::new(-3.8, 8.0),
        Point::new(-7.4, 6.0),
        Point::new(-5.2, 2.2),
        Point::new(-8.4, -0.5),
        Point::new(-4.2, -3.5),
        Point::new(-6.8, -5.5),
        Point::new(-4.2, -8.5),
    ];
    let mut out = vec![mp_fill(
        smooth_closed_path(&ctrl, 4),
        FillPattern::TatamiStandard,
        25.0,
    )];
    // Central rib & side veins
    out.push(mp_run(
        &[Point::new(0.0, -13.0), Point::new(0.0, 9.5)],
        false,
        RunStyle::TripleBean,
        1.0,
    ));
    for &(y, dx, dy) in &[(-5.5, 4.5, 1.5), (-1.0, 5.8, 2.2), (3.8, 4.6, 2.4)] {
        out.push(mp_run(
            &[Point::new(0.0, y), Point::new(dx, y + dy)],
            false,
            RunStyle::Single,
            0.6,
        ));
        out.push(mp_run(
            &[Point::new(0.0, y), Point::new(-dx, y + dy)],
            false,
            RunStyle::Single,
            0.6,
        ));
    }
    out
}

fn motif_maple_leaf() -> Vec<MotifPiece> {
    let pts = [
        Point::new(0.0, -7.2),
        Point::new(5.5, -8.0),
        Point::new(9.5, -5.2),
        Point::new(6.6, -2.4),
        Point::new(12.2, 1.2),
        Point::new(9.6, 3.8),
        Point::new(10.8, 6.2),
        Point::new(5.6, 4.8),
        Point::new(4.2, 9.6),
        Point::new(2.0, 8.8),
        Point::new(0.0, 13.0),
        Point::new(-2.0, 8.8),
        Point::new(-4.2, 9.6),
        Point::new(-5.6, 4.8),
        Point::new(-10.8, 6.2),
        Point::new(-9.6, 3.8),
        Point::new(-12.2, 1.2),
        Point::new(-6.6, -2.4),
        Point::new(-9.5, -5.2),
        Point::new(-5.5, -8.0),
    ];
    let mut out = vec![mp_fill(
        BezierPath::from_polyline(&pts, true),
        FillPattern::TatamiStandard,
        15.0,
    )];
    out.push(mp_run(
        &[
            Point::new(-0.8, -13.0),
            Point::new(0.0, -7.0),
            Point::new(0.0, 10.5),
        ],
        false,
        RunStyle::TripleBean,
        1.1,
    ));
    for &(tx, ty) in &[(8.8, 1.6), (-8.8, 1.6), (7.2, -5.0), (-7.2, -5.0)] {
        out.push(mp_run(
            &[Point::new(0.0, -6.5), Point::new(tx, ty)],
            false,
            RunStyle::Single,
            0.6,
        ));
    }
    out
}

fn motif_pine_tree() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    // Trunk
    out.push(mp_satin(smooth_satin_rail(
        &[Point::new(0.0, -12.0), Point::new(0.0, -7.2)],
        2.6,
    )));
    // 3 tiered sculpted evergreen boughs (bottom to top)
    let tiers = [(-7.5, -0.5, 9.5), (-2.2, 5.2, 7.6), (3.4, 12.2, 5.2)];
    for &(y0, y1, hw) in &tiers {
        let left = sample_quad(
            Point::new(-hw, y0),
            Point::new(-hw * 0.42, (y0 + y1) * 0.5),
            Point::new(0.0, y1),
            8,
        );
        let right = sample_quad(
            Point::new(hw, y0),
            Point::new(hw * 0.42, (y0 + y1) * 0.5),
            Point::new(0.0, y1),
            8,
        );
        let mut poly = left;
        for &p in right.iter().rev().skip(1) {
            poly.push(p);
        }
        out.push(mp_fill(
            BezierPath::from_polyline(&poly, true),
            FillPattern::TatamiStandard,
            90.0,
        ));
    }
    out
}

fn motif_fern_frond() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    let spine = sample_cubic(
        Point::new(-1.5, -15.0),
        Point::new(-1.2, -4.0),
        Point::new(0.5, 6.0),
        Point::new(3.2, 14.8),
        18,
    );
    out.push(mp_run(&spine, false, RunStyle::StemStitch, 1.1));
    let cum = cumulative_lengths(&spine);
    let total = *cum.last().unwrap_or(&1.0);
    for i in 1..=9 {
        let frac = 0.14 + 0.78 * (i as f64 / 9.5);
        let (pos, tan) = sample_polyline_at(&spine, &cum, total * frac);
        let perp = tan.perp();
        let taper = 1.0 - (frac - 0.25).max(0.0) * 0.85;
        let len = (7.2 * taper).max(2.0);
        let w = (1.65 * taper).max(0.85);
        let l_dir = tan.scale(0.45).add(perp.scale(0.89)).normalize();
        let r_dir = tan.scale(0.45).sub(perp.scale(0.89)).normalize();
        out.push(mp_satin(petal_rail(
            pos,
            pos.add(l_dir.scale(len)),
            w,
            0.35,
        )));
        out.push(mp_satin(petal_rail(
            pos,
            pos.add(r_dir.scale(len)),
            w,
            -0.35,
        )));
    }
    out
}

fn motif_rose_bud() -> Vec<MotifPiece> {
    let swirl = sample_arc(Point::new(0.0, 4.4), 2.1, 1.4, 0.2, 1.8 * PI, 14);
    vec![
        mp_run(
            &[Point::new(0.0, -10.5), Point::new(0.0, -3.0)],
            false,
            RunStyle::StemStitch,
            1.2,
        ),
        mp_satin(petal_rail(
            Point::new(0.0, -4.2),
            Point::new(-5.2, -0.5),
            1.7,
            0.9,
        )),
        mp_satin(petal_rail(
            Point::new(0.0, -4.2),
            Point::new(5.2, -0.5),
            1.7,
            -0.9,
        )),
        mp_satin(petal_rail(
            Point::new(-1.0, -3.5),
            Point::new(-4.8, 7.2),
            3.4,
            2.1,
        )),
        mp_satin(petal_rail(
            Point::new(1.0, -3.5),
            Point::new(4.8, 7.2),
            3.4,
            -2.1,
        )),
        mp_satin(petal_rail(
            Point::new(0.0, -2.8),
            Point::new(0.0, 9.2),
            4.2,
            0.4,
        )),
        mp_run(&swirl, false, RunStyle::TripleBean, 0.8),
    ]
}

fn motif_olive_sprig() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    let twig = sample_cubic(
        Point::new(-11.0, -7.5),
        Point::new(-4.0, -2.5),
        Point::new(3.5, 2.5),
        Point::new(11.5, 8.0),
        16,
    );
    out.push(mp_run(&twig, false, RunStyle::StemStitch, 1.2));
    let leaves = [
        (Point::new(-7.5, -5.0), Point::new(-12.5, 0.8), 1.9),
        (Point::new(-5.5, -3.5), Point::new(-1.2, -9.0), 1.9),
        (Point::new(-1.0, -0.5), Point::new(-6.2, 5.5), 2.1),
        (Point::new(1.2, 1.0), Point::new(6.8, -4.2), 2.1),
        (Point::new(5.5, 3.8), Point::new(1.2, 9.8), 2.0),
        (Point::new(7.5, 5.2), Point::new(13.2, 1.8), 1.9),
        (Point::new(10.5, 7.4), Point::new(14.5, 10.6), 1.8),
    ];
    for (b, t, w) in leaves {
        out.push(mp_satin(petal_rail(b, t, w, 0.5)));
    }
    // 3 plump olives along the twig
    for &(ox, oy) in &[(-2.8, -4.4), (2.8, 4.6), (7.0, 2.0)] {
        out.push(mp_satin(petal_rail(
            Point::new(ox - 1.3, oy - 0.8),
            Point::new(ox + 1.3, oy + 0.8),
            2.2,
            0.0,
        )));
    }
    out
}

fn motif_clover_leaf() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    // Curved stem
    let stem = sample_quad(
        Point::new(0.0, -0.5),
        Point::new(-1.5, -5.5),
        Point::new(-4.2, -9.2),
        10,
    );
    out.push(mp_run(&stem, false, RunStyle::StemStitch, 1.3));
    // 4 heart-shaped clover leaflets
    for i in 0..4 {
        let a = PI * 0.25 + PI * 0.5 * (i as f64);
        let dir = Point::new(a.cos(), a.sin());
        let perp = dir.perp();
        out.push(mp_satin(petal_rail(
            Point::new(0.0, 0.0),
            dir.scale(8.2).add(perp.scale(1.8)),
            3.2,
            1.2,
        )));
        out.push(mp_satin(petal_rail(
            Point::new(0.0, 0.0),
            dir.scale(8.2).sub(perp.scale(1.8)),
            3.2,
            -1.2,
        )));
    }
    out
}

// ===========================================================================
// HERALDIC & FRAMES (8)
// ===========================================================================

fn motif_crown_mini() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    // Arched base band
    let band = sample_quad(
        Point::new(-8.0, -4.8),
        Point::new(0.0, -3.0),
        Point::new(8.0, -4.8),
        12,
    );
    out.push(mp_satin(smooth_satin_rail(&band, 2.4)));
    // 3 crown spires
    out.push(mp_satin(diamond_ray_rail(
        Point::new(-6.8, -3.8),
        Point::new(-8.6, 5.2),
        2.4,
        1.6,
        0.3,
    )));
    out.push(mp_satin(diamond_ray_rail(
        Point::new(0.0, -3.2),
        Point::new(0.0, 7.6),
        3.0,
        2.0,
        0.35,
    )));
    out.push(mp_satin(diamond_ray_rail(
        Point::new(6.8, -3.8),
        Point::new(8.6, 5.2),
        2.4,
        1.6,
        0.3,
    )));
    // Connecting crown scallops & pearl tips
    out.push(mp_satin(smooth_satin_rail(
        &[
            Point::new(-7.4, -1.2),
            Point::new(-3.6, 1.2),
            Point::new(0.0, -0.6),
            Point::new(3.6, 1.2),
            Point::new(7.4, -1.2),
        ],
        1.5,
    )));
    for &(px, py) in &[(-8.6, 6.2), (0.0, 8.7), (8.6, 6.2)] {
        out.push(mp_satin(smooth_satin_rail(
            &[Point::new(px - 0.9, py), Point::new(px + 0.9, py)],
            1.8,
        )));
    }
    out
}

fn motif_shield_frame() -> Vec<MotifPiece> {
    let left_edge = sample_cubic(
        Point::new(-16.5, 17.5),
        Point::new(-17.0, 1.0),
        Point::new(-13.5, -12.0),
        Point::new(0.0, -20.5),
        14,
    );
    let right_edge = sample_cubic(
        Point::new(0.0, -20.5),
        Point::new(13.5, -12.0),
        Point::new(17.0, 1.0),
        Point::new(16.5, 17.5),
        14,
    );
    let top_edge = sample_quad(
        Point::new(-16.5, 17.5),
        Point::new(0.0, 20.2),
        Point::new(16.5, 17.5),
        12,
    );
    let mut inner: Vec<Point> = top_edge
        .iter()
        .chain(right_edge.iter().rev())
        .chain(left_edge.iter().rev())
        .map(|p| p.scale(0.84))
        .collect();
    inner = dedupe_polyline(&inner, 0.05);
    vec![
        mp_satin(smooth_satin_rail(&top_edge, 2.8)),
        mp_satin(smooth_satin_rail(&left_edge, 2.8)),
        mp_satin(smooth_satin_rail(&right_edge, 2.8)),
        mp_run(&inner, true, RunStyle::TripleBean, 0.9),
    ]
}

fn motif_banner_ribbon() -> Vec<MotifPiece> {
    let top_arc = sample_quad(
        Point::new(-16.5, 3.2),
        Point::new(0.0, 7.4),
        Point::new(16.5, 3.2),
        16,
    );
    let bot_arc = sample_quad(
        Point::new(-16.5, -5.2),
        Point::new(0.0, -1.0),
        Point::new(16.5, -5.2),
        16,
    );
    let left_tail = vec![
        Point::new(-16.5, 3.2),
        Point::new(-23.0, 1.0),
        Point::new(-19.5, -3.2),
        Point::new(-23.0, -7.4),
        Point::new(-14.0, -7.0),
        Point::new(-16.5, -5.2),
    ];
    let right_tail = vec![
        Point::new(16.5, 3.2),
        Point::new(23.0, 1.0),
        Point::new(19.5, -3.2),
        Point::new(23.0, -7.4),
        Point::new(14.0, -7.0),
        Point::new(16.5, -5.2),
    ];
    vec![
        mp_satin(smooth_satin_rail(&top_arc, 1.9)),
        mp_satin(smooth_satin_rail(&bot_arc, 1.9)),
        mp_satin(smooth_satin_rail(
            &[Point::new(-16.5, -5.2), Point::new(-16.5, 3.2)],
            1.7,
        )),
        mp_satin(smooth_satin_rail(
            &[Point::new(16.5, -5.2), Point::new(16.5, 3.2)],
            1.7,
        )),
        mp_run(&left_tail, false, RunStyle::TripleBean, 1.1),
        mp_run(&right_tail, false, RunStyle::TripleBean, 1.1),
    ]
}

fn motif_anchor_mini() -> Vec<MotifPiece> {
    let arm = sample_cubic(
        Point::new(-8.2, -2.0),
        Point::new(-5.8, -9.8),
        Point::new(5.8, -9.8),
        Point::new(8.2, -2.0),
        16,
    );
    vec![
        mp_satin(satin_ring(Point::new(0.0, 9.0), 2.1, 1.3, 16)),
        mp_satin(smooth_satin_rail(
            &[Point::new(-5.8, 4.6), Point::new(5.8, 4.6)],
            1.8,
        )),
        mp_satin(tapered_satin_rail(
            &[Point::new(0.0, 7.0), Point::new(0.0, -8.8)],
            &[1.7, 2.6],
            false,
        )),
        mp_satin(smooth_satin_rail(&arm, 2.1)),
        mp_satin(diamond_ray_rail(
            Point::new(-7.4, -3.0),
            Point::new(-9.6, 0.2),
            2.4,
            1.4,
            0.35,
        )),
        mp_satin(diamond_ray_rail(
            Point::new(7.4, -3.0),
            Point::new(9.6, 0.2),
            2.4,
            1.4,
            0.35,
        )),
    ]
}

fn motif_compass_rose() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    // 4 ordinal minor needles
    for i in 0..4 {
        let a = PI * 0.25 + PI * 0.5 * (i as f64);
        out.push(mp_satin(diamond_ray_rail(
            Point::new(0.0, 0.0),
            Point::new(8.6 * a.cos(), 8.6 * a.sin()),
            1.8,
            2.4,
            0.28,
        )));
    }
    // 4 cardinal major needles
    for i in 0..4 {
        let a = PI * 0.5 * (i as f64);
        out.push(mp_satin(diamond_ray_rail(
            Point::new(0.0, 0.0),
            Point::new(13.0 * a.cos(), 13.0 * a.sin()),
            2.2,
            3.2,
            0.25,
        )));
    }
    out.push(mp_satin(satin_ring(Point::new(0.0, 0.0), 5.6, 1.2, 24)));
    out
}

fn motif_fleur_de_lis() -> Vec<MotifPiece> {
    let left_petal = sample_cubic(
        Point::new(-1.4, -3.5),
        Point::new(-9.5, 0.5),
        Point::new(-10.0, 8.2),
        Point::new(-4.8, 6.2),
        14,
    );
    let right_petal = sample_cubic(
        Point::new(1.4, -3.5),
        Point::new(9.5, 0.5),
        Point::new(10.0, 8.2),
        Point::new(4.8, 6.2),
        14,
    );
    let w_side: Vec<f64> = (0..left_petal.len())
        .map(|i| {
            let t = i as f64 / (left_petal.len() - 1) as f64;
            (2.8 * (PI * t).sin()).max(0.9)
        })
        .collect();
    vec![
        mp_satin(petal_rail(
            Point::new(0.0, -5.0),
            Point::new(0.0, 12.2),
            4.2,
            0.0,
        )),
        mp_satin(tapered_satin_rail(&left_petal, &w_side, true)),
        mp_satin(tapered_satin_rail(&right_petal, &w_side, true)),
        mp_satin(smooth_satin_rail(
            &[Point::new(-5.8, -3.2), Point::new(5.8, -3.2)],
            2.0,
        )),
        mp_satin(petal_rail(
            Point::new(0.0, -3.5),
            Point::new(0.0, -11.2),
            2.8,
            0.0,
        )),
        mp_satin(petal_rail(
            Point::new(-1.0, -3.6),
            Point::new(-4.8, -9.2),
            1.8,
            -0.8,
        )),
        mp_satin(petal_rail(
            Point::new(1.0, -3.6),
            Point::new(4.8, -9.2),
            1.8,
            0.8,
        )),
    ]
}

fn motif_crest_oval() -> Vec<MotifPiece> {
    vec![
        mp_satin(satin_ellipse_ring(
            Point::new(0.0, 0.0),
            17.5,
            22.0,
            2.6,
            36,
        )),
        mp_run_path(
            BezierPath::ellipse(Point::new(0.0, 0.0), 14.5, 19.0),
            RunStyle::TripleBean,
            0.9,
        ),
        // Top and bottom diamond finials
        mp_satin(diamond_ray_rail(
            Point::new(0.0, 20.5),
            Point::new(0.0, 25.0),
            2.2,
            2.6,
            0.35,
        )),
        mp_satin(diamond_ray_rail(
            Point::new(0.0, -20.5),
            Point::new(0.0, -25.0),
            2.2,
            2.6,
            0.35,
        )),
    ]
}

fn motif_diamond_frame() -> Vec<MotifPiece> {
    let outer = [
        Point::new(0.0, 20.0),
        Point::new(15.0, 0.0),
        Point::new(0.0, -20.0),
        Point::new(-15.0, 0.0),
    ];
    let inner: Vec<Point> = outer.iter().map(|p| p.scale(0.82)).collect();
    let mut out = Vec::new();
    for i in 0..4 {
        let a = outer[i];
        let b = outer[(i + 1) % 4];
        out.push(mp_satin(smooth_satin_rail(&[a, b], 2.4)));
    }
    out.push(mp_run(&inner, true, RunStyle::TripleBean, 0.9));
    out
}

// ===========================================================================
// GEOMETRIC & QUILT MOTIFS (8)
// ===========================================================================

fn motif_star_n(points: usize, outer_r: f64, width: f64) -> Vec<MotifPiece> {
    (0..points)
        .map(|i| {
            let a = PI * 0.5 + 2.0 * PI * (i as f64) / (points as f64);
            let tip = Point::new(outer_r * a.cos(), outer_r * a.sin());
            mp_satin(diamond_ray_rail(
                Point::new(0.0, 0.0),
                tip,
                width * 0.95,
                width * 1.15,
                0.28,
            ))
        })
        .collect()
}

fn motif_hex_honeycomb() -> Vec<MotifPiece> {
    let r = 7.4;
    let dx = r * 1.5;
    let dy = r * 3.0_f64.sqrt() * 0.5;
    let centers = [
        Point::new(-dx * 0.5, dy * 0.6),
        Point::new(dx * 0.5, dy * 0.6),
        Point::new(0.0, -dy * 0.6),
    ];
    let mut out = Vec::new();
    for c in centers {
        let hex = regular_polygon_path(c, r, 6, 0.0);
        out.push(mp_run_path(hex, RunStyle::SatinBorder, 1.7));
    }
    out
}

fn motif_celtic_knot() -> Vec<MotifPiece> {
    // Classic 3-lobe Celtic triquetra with clean over-under gaps at crossings.
    let mut out = Vec::new();
    let r = 8.4;
    for k in 0..3 {
        let a = PI * 0.5 + 2.0 * PI * (k as f64) / 3.0;
        let apex = Point::new(r * 1.42 * a.cos(), r * 1.42 * a.sin());
        let a_prev = a - 2.0 * PI / 3.0;
        let a_next = a + 2.0 * PI / 3.0;
        let left_mid = Point::new(r * 0.72 * a_prev.cos(), r * 0.72 * a_prev.sin());
        let right_mid = Point::new(r * 0.72 * a_next.cos(), r * 0.72 * a_next.sin());
        let arc_l = sample_quad(left_mid, apex, Point::new(0.0, 0.0).lerp(apex, 0.95), 10);
        let arc_r = sample_quad(Point::new(0.0, 0.0).lerp(apex, 0.95), apex, right_mid, 10);
        let mut strand = arc_l;
        strand.extend(arc_r.into_iter().skip(1));
        out.push(mp_satin(smooth_satin_rail(&strand, 2.2)));
    }
    out.push(mp_satin(satin_ring(Point::new(0.0, 0.0), 6.2, 1.8, 28)));
    out
}

fn motif_chevron_band() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    for &y_off in &[-2.8, 2.8] {
        let pts = [
            Point::new(-12.0, y_off - 2.4),
            Point::new(-6.0, y_off + 2.4),
            Point::new(0.0, y_off - 2.4),
            Point::new(6.0, y_off + 2.4),
            Point::new(12.0, y_off - 2.4),
        ];
        for w in pts.windows(2) {
            out.push(mp_satin(smooth_satin_rail(w, 1.9)));
        }
    }
    out
}

fn motif_scallop_arch() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    for i in -1..=1 {
        let cx = (i as f64) * 8.0;
        let arch = sample_arc(Point::new(cx, -2.5), 4.0, 4.8, 0.0, PI, 12);
        out.push(mp_satin(smooth_satin_rail(&arch, 1.9)));
        // Eyelet dot centered inside each scallop arch
        out.push(mp_satin(smooth_satin_rail(
            &[Point::new(cx - 0.8, -0.5), Point::new(cx + 0.8, -0.5)],
            1.6,
        )));
    }
    out.push(mp_run(
        &[Point::new(-12.0, -3.2), Point::new(12.0, -3.2)],
        false,
        RunStyle::TripleBean,
        0.9,
    ));
    out
}

fn motif_art_deco_fan() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    // Double arched outer rim
    out.push(mp_satin(satin_arc(
        Point::new(0.0, -6.5),
        12.0,
        12.0,
        0.12 * PI,
        0.88 * PI,
        1.9,
        18,
    )));
    out.push(mp_run(
        &sample_arc(Point::new(0.0, -6.5), 9.2, 9.2, 0.14 * PI, 0.86 * PI, 16),
        false,
        RunStyle::TripleBean,
        0.9,
    ));
    // 7 radiating Art Deco sunrays
    for i in 0..7 {
        let t = i as f64 / 6.0;
        let a = (0.16 + 0.68 * t) * PI;
        let r_end = if i % 2 == 1 { 11.4 } else { 9.0 };
        out.push(mp_satin(diamond_ray_rail(
            Point::new(0.0, -6.5),
            Point::new(r_end * a.cos(), -6.5 + r_end * a.sin()),
            1.1,
            1.7,
            0.65,
        )));
    }
    out
}

fn motif_sunburst() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    for i in 0..12 {
        let a = 2.0 * PI * (i as f64) / 12.0;
        let r0 = 3.8;
        let r1 = if i % 2 == 0 { 12.0 } else { 8.4 };
        out.push(mp_satin(diamond_ray_rail(
            Point::new(r0 * a.cos(), r0 * a.sin()),
            Point::new(r1 * a.cos(), r1 * a.sin()),
            1.5,
            1.9,
            0.25,
        )));
    }
    out.push(mp_satin(satin_ring(Point::new(0.0, 0.0), 3.4, 2.0, 20)));
    out
}

// ===========================================================================
// SASHIKO MOTIFS (4) — Pure crisp TripleBean Japanese textile geometry
// ===========================================================================

fn motif_asanoha_tile() -> Vec<MotifPiece> {
    let r = 13.5;
    let mut out = Vec::new();
    let hex_pts: Vec<Point> = (0..6)
        .map(|i| {
            let a = PI / 6.0 + (i as f64) * PI / 3.0;
            Point::new(r * a.cos(), r * a.sin())
        })
        .collect();
    // Outer hexagon
    out.push(mp_run(&hex_pts, true, RunStyle::TripleBean, 0.9));
    // 6 radial spokes + 6 internal Asanoha hemp-leaf centroids
    for i in 0..6 {
        let a = hex_pts[i];
        let b = hex_pts[(i + 1) % 6];
        let c = Point::new(0.0, 0.0);
        let centroid = Point::new((a.x + b.x) / 3.0, (a.y + b.y) / 3.0);
        out.push(mp_run(&[c, a], false, RunStyle::TripleBean, 0.9));
        out.push(mp_run(&[centroid, c], false, RunStyle::TripleBean, 0.9));
        out.push(mp_run(&[centroid, a], false, RunStyle::TripleBean, 0.9));
        out.push(mp_run(&[centroid, b], false, RunStyle::TripleBean, 0.9));
    }
    out
}

fn motif_seigaiha_wave() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    let centers = [
        Point::new(-6.5, -5.0),
        Point::new(6.5, -5.0),
        Point::new(0.0, 1.0),
    ];
    for c in centers {
        for &r in &[2.6, 5.0, 7.4] {
            let arc = sample_arc(c, r, r, 0.10 * PI, 0.90 * PI, 14);
            out.push(mp_run(&arc, false, RunStyle::TripleBean, 0.9));
        }
    }
    out
}

fn motif_shippo_circle() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    let r = 7.2;
    let offsets = [
        Point::new(0.0, 0.0),
        Point::new(r, 0.0),
        Point::new(-r, 0.0),
        Point::new(0.0, r),
        Point::new(0.0, -r),
    ];
    for c in offsets {
        out.push(mp_run_path(
            BezierPath::circle(c, r),
            RunStyle::TripleBean,
            0.9,
        ));
    }
    out
}

fn motif_kaki_no_hana() -> Vec<MotifPiece> {
    // Traditional Persimmon Flower (Kaki-no-Hana): woven cross-grid of alternating dashes.
    let mut out = Vec::new();
    let step = 4.8;
    for row in -2..=2 {
        let y = (row as f64) * step;
        let shift = if row % 2 == 0 { 0.0 } else { step };
        let mut x = -10.0 + shift * 0.5;
        while x < 9.5 {
            out.push(mp_run(
                &[Point::new(x, y), Point::new((x + step * 0.85).min(11.0), y)],
                false,
                RunStyle::TripleBean,
                0.9,
            ));
            x += step * 1.4;
        }
    }
    for col in -2..=2 {
        let x = (col as f64) * step;
        let shift = if col % 2 == 0 { 0.0 } else { step };
        let mut y = -10.0 + shift * 0.5;
        while y < 9.5 {
            out.push(mp_run(
                &[Point::new(x, y), Point::new(x, (y + step * 0.85).min(11.0))],
                false,
                RunStyle::TripleBean,
                0.9,
            ));
            y += step * 1.4;
        }
    }
    out
}

// ===========================================================================
// CRAFT & ICONS (6)
// ===========================================================================

fn motif_honeybee() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    // Forewings & hindwings (satin outlines + delicate veins)
    for &sx in &[-1.0, 1.0] {
        let fore = sample_cubic(
            Point::new(sx * 1.4, 2.0),
            Point::new(sx * 10.5, 6.8),
            Point::new(sx * 11.2, 0.2),
            Point::new(sx * 1.6, 0.2),
            14,
        );
        out.push(mp_run(&fore, true, RunStyle::TripleBean, 1.0));
        let hind = sample_cubic(
            Point::new(sx * 1.4, 0.0),
            Point::new(sx * 7.5, -1.2),
            Point::new(sx * 6.5, -5.8),
            Point::new(sx * 1.5, -2.0),
            12,
        );
        out.push(mp_run(&hind, true, RunStyle::Single, 0.7));
        // Antennae
        let ant = sample_quad(
            Point::new(sx * 0.8, 6.6),
            Point::new(sx * 2.2, 9.6),
            Point::new(sx * 4.0, 10.2),
            8,
        );
        out.push(mp_run(&ant, false, RunStyle::TripleBean, 0.8));
    }
    // Head, thorax, striped satin abdomen
    out.push(mp_satin(petal_rail(
        Point::new(0.0, 4.4),
        Point::new(0.0, 7.4),
        3.2,
        0.0,
    )));
    out.push(mp_satin(petal_rail(
        Point::new(0.0, -0.5),
        Point::new(0.0, 4.8),
        4.6,
        0.0,
    )));
    // Abdomen striped bands
    for &(y, hw) in &[(-2.2, 2.7), (-4.4, 2.9), (-6.6, 2.3), (-8.6, 1.4)] {
        out.push(mp_satin(smooth_satin_rail(
            &[Point::new(-hw, y), Point::new(hw, y)],
            1.65,
        )));
    }
    out
}

fn motif_coffee_bean() -> Vec<MotifPiece> {
    let left_half = sample_arc(Point::new(-0.3, 0.0), 4.8, 6.8, 0.52 * PI, 1.48 * PI, 14);
    let right_half = sample_arc(Point::new(0.3, 0.0), 4.8, 6.8, -0.48 * PI, 0.48 * PI, 14);
    let crease = sample_cubic(
        Point::new(-0.2, 6.0),
        Point::new(1.8, 2.2),
        Point::new(-1.8, -2.2),
        Point::new(0.2, -6.0),
        12,
    );
    vec![
        mp_satin(smooth_satin_rail(&left_half, 2.4)),
        mp_satin(smooth_satin_rail(&right_half, 2.4)),
        mp_run(&crease, false, RunStyle::TripleBean, 1.0),
    ]
}

fn motif_needle_thread() -> Vec<MotifPiece> {
    let thread_loop = sample_cubic(
        Point::new(8.2, 8.2),
        Point::new(14.5, 2.0),
        Point::new(-14.0, -2.5),
        Point::new(-6.0, -10.5),
        18,
    );
    let thread_tail = sample_quad(
        Point::new(-6.0, -10.5),
        Point::new(2.0, -14.2),
        Point::new(11.0, -8.5),
        12,
    );
    vec![
        mp_run(&thread_loop, false, RunStyle::StemStitch, 1.3),
        mp_run(&thread_tail, false, RunStyle::StemStitch, 1.3),
        // Tapered satin embroidery needle shaft with needle eye
        mp_satin(tapered_satin_rail(
            &[Point::new(-10.5, -10.5), Point::new(8.8, 8.8)],
            &[0.6, 2.1],
            false,
        )),
        mp_satin(satin_ellipse_ring(Point::new(7.4, 7.4), 1.4, 0.9, 0.9, 14)),
    ]
}

fn motif_heart_satin() -> Vec<MotifPiece> {
    // Classic split-rail puffed satin heart: left & right curved tapered lobes meeting cleanly.
    let left_lobe = sample_cubic(
        Point::new(0.0, -8.4),
        Point::new(-8.6, -2.5),
        Point::new(-9.6, 6.8),
        Point::new(-3.2, 7.6),
        16,
    );
    let right_lobe = sample_cubic(
        Point::new(0.0, -8.4),
        Point::new(8.6, -2.5),
        Point::new(9.6, 6.8),
        Point::new(3.2, 7.6),
        16,
    );
    let widths: Vec<f64> = (0..left_lobe.len())
        .map(|i| {
            let t = i as f64 / (left_lobe.len() - 1) as f64;
            1.4 + 3.4 * (PI * t.powf(0.75)).sin()
        })
        .collect();
    vec![
        mp_satin(tapered_satin_rail(&left_lobe, &widths, true)),
        mp_satin(tapered_satin_rail(&right_lobe, &widths, true)),
        mp_satin(petal_rail(
            Point::new(-3.4, 7.4),
            Point::new(0.0, 3.8),
            3.2,
            0.8,
        )),
        mp_satin(petal_rail(
            Point::new(3.4, 7.4),
            Point::new(0.0, 3.8),
            3.2,
            -0.8,
        )),
    ]
}

fn motif_paw_print() -> Vec<MotifPiece> {
    let pad = smooth_closed_path(
        &[
            Point::new(0.0, -6.5),
            Point::new(5.4, -6.0),
            Point::new(6.2, -1.8),
            Point::new(3.2, 1.8),
            Point::new(0.0, 2.6),
            Point::new(-3.2, 1.8),
            Point::new(-6.2, -1.8),
            Point::new(-5.4, -6.0),
        ],
        4,
    );
    let mut out = vec![mp_fill(pad, FillPattern::Contour, 0.0)];
    let toes = [
        (Point::new(-6.8, 3.0), Point::new(-7.8, 6.2), 2.8),
        (Point::new(-2.4, 5.2), Point::new(-2.8, 9.0), 3.1),
        (Point::new(2.4, 5.2), Point::new(2.8, 9.0), 3.1),
        (Point::new(6.8, 3.0), Point::new(7.8, 6.2), 2.8),
    ];
    for (b, t, w) in toes {
        out.push(mp_satin(petal_rail(b, t, w, 0.0)));
    }
    out
}

fn motif_butterfly() -> Vec<MotifPiece> {
    let mut out = Vec::new();
    for &sx in &[-1.0, 1.0] {
        // Upper wing
        out.push(mp_satin(petal_rail(
            Point::new(sx * 1.2, 1.0),
            Point::new(sx * 11.4, 8.6),
            5.8,
            sx * 2.2,
        )));
        // Lower wing
        out.push(mp_satin(petal_rail(
            Point::new(sx * 1.2, -0.8),
            Point::new(sx * 8.6, -7.8),
            4.6,
            -sx * 1.8,
        )));
        // Antenna
        let ant = sample_quad(
            Point::new(sx * 0.6, 5.4),
            Point::new(sx * 2.4, 9.2),
            Point::new(sx * 4.8, 9.8),
            8,
        );
        out.push(mp_run(&ant, false, RunStyle::TripleBean, 0.8));
    }
    // Slender body
    out.push(mp_satin(petal_rail(
        Point::new(0.0, -7.2),
        Point::new(0.0, 6.0),
        2.4,
        0.0,
    )));
    out
}

// ===========================================================================
// CURVED MOTIF RUN ENGINE (`expand_motif_run`)
// ===========================================================================

/// Step a decorative motif smoothly along any straight or curved `BezierPath` with
/// arc-length curve bending and tangent rotation.
pub fn expand_motif_run(
    path: &BezierPath,
    motif_id: &str,
    spacing_mm: f64,
    width_mm: f64,
) -> Vec<Vec<Point>> {
    let polylines = path.flatten(0.15);
    if polylines.is_empty() {
        return Vec::new();
    }

    let step = spacing_mm.abs().clamp(1.5, 45.0);
    let w = width_mm.abs().clamp(1.0, 25.0);
    let unit_strokes = motif_run_unit(motif_id);
    let mut out = Vec::new();

    for poly in polylines {
        let clean = dedupe_polyline(&poly, 0.02);
        if clean.len() < 2 {
            continue;
        }
        let cum = cumulative_lengths(&clean);
        let total = *cum.last().unwrap_or(&0.0);
        if total < 0.5 {
            continue;
        }

        let count = (total / step).floor().max(1.0) as usize;
        let actual_step = total / (count as f64);

        for k in 0..count {
            let s0 = (k as f64) * actual_step;
            for stroke in &unit_strokes {
                let mut mapped = Vec::with_capacity(stroke.len());
                for &(u, v) in stroke {
                    let s = (s0 + u * actual_step).clamp(0.0, total);
                    let (pos, tan) = sample_polyline_at(&clean, &cum, s);
                    let norm = tan.perp();
                    mapped.push(pos.add(norm.scale(v * w)));
                }
                let clean_mapped = dedupe_polyline(&mapped, 0.02);
                if clean_mapped.len() >= 2 {
                    out.push(clean_mapped);
                }
            }
        }
    }

    if out.is_empty() {
        path.flatten(0.2)
    } else {
        out
    }
}

/// Normalized repeating tile strokes for curved motif runs:
/// `u` in `[0.0, 1.0]` along the path step, `v` in `[-0.5, +0.5]` across the path width.
fn motif_run_unit(motif_id: &str) -> Vec<Vec<(f64, f64)>> {
    match motif_id.trim().to_ascii_lowercase().as_str() {
        "scallop_arch" => {
            let arch: Vec<(f64, f64)> = (0..=10)
                .map(|i| {
                    let t = i as f64 / 10.0;
                    (t, 0.5 * (PI * t).sin())
                })
                .collect();
            vec![arch]
        }
        "seigaiha_wave" => {
            let outer: Vec<(f64, f64)> = (0..=10)
                .map(|i| {
                    let t = i as f64 / 10.0;
                    (t, 0.5 * (PI * t).sin())
                })
                .collect();
            let inner: Vec<(f64, f64)> = (0..=8)
                .map(|i| {
                    let t = 0.2 + 0.6 * (i as f64 / 8.0);
                    (t, 0.28 * (PI * (t - 0.2) / 0.6).sin())
                })
                .collect();
            vec![outer, inner]
        }
        "chevron_band" => vec![vec![(0.0, -0.45), (0.5, 0.45), (1.0, -0.45)]],
        "diamond_frame" | "asanoha_tile" => vec![vec![
            (0.0, 0.0),
            (0.5, 0.48),
            (1.0, 0.0),
            (0.5, -0.48),
            (0.0, 0.0),
        ]],
        "star_5" | "star_8" | "sunburst" | "compass_rose" => {
            let mut pts = Vec::with_capacity(11);
            for i in 0..=10 {
                let a = PI * 0.5 + 2.0 * PI * (i as f64) / 10.0;
                let r = if i % 2 == 0 { 0.46 } else { 0.19 };
                pts.push((0.5 + r * a.cos(), r * a.sin()));
            }
            vec![
                vec![(0.0, 0.0), (0.15, 0.0)],
                pts,
                vec![(0.85, 0.0), (1.0, 0.0)],
            ]
        }
        "hex_honeycomb" => vec![vec![
            (0.0, 0.0),
            (0.25, 0.44),
            (0.75, 0.44),
            (1.0, 0.0),
            (0.75, -0.44),
            (0.25, -0.44),
            (0.0, 0.0),
        ]],
        "celtic_knot" | "shippo_circle" => {
            let top: Vec<(f64, f64)> = (0..=10)
                .map(|i| {
                    let t = i as f64 / 10.0;
                    (t, 0.42 * (2.0 * PI * t).sin())
                })
                .collect();
            let bot: Vec<(f64, f64)> = (0..=10)
                .map(|i| {
                    let t = i as f64 / 10.0;
                    (t, -0.42 * (2.0 * PI * t).sin())
                })
                .collect();
            vec![top, bot]
        }
        "laurel_branch_l" | "laurel_branch_r" | "olive_sprig" | "fern_frond" | "lavender_stem" => {
            vec![
                vec![(0.0, 0.0), (1.0, 0.0)],
                vec![(0.2, 0.0), (0.55, 0.44), (0.72, 0.18), (0.2, 0.0)],
                vec![(0.45, 0.0), (0.82, -0.44), (0.95, -0.16), (0.45, 0.0)],
            ]
        }
        "heart_satin" => vec![vec![
            (0.0, 0.0),
            (0.25, 0.0),
            (0.50, -0.45),
            (0.80, 0.08),
            (0.70, 0.44),
            (0.50, 0.22),
            (0.30, 0.44),
            (0.20, 0.08),
            (0.50, -0.45),
            (0.75, 0.0),
            (1.0, 0.0),
        ]],
        "kaki_no_hana" => vec![
            vec![(0.0, 0.0), (1.0, 0.0)],
            vec![(0.5, -0.45), (0.5, 0.45)],
            vec![(0.25, -0.25), (0.75, 0.25)],
            vec![(0.25, 0.25), (0.75, -0.25)],
        ],
        "art_deco_fan" => vec![
            vec![(0.0, -0.35), (0.5, 0.45), (1.0, -0.35)],
            vec![(0.5, -0.40), (0.20, 0.28)],
            vec![(0.5, -0.40), (0.50, 0.45)],
            vec![(0.5, -0.40), (0.80, 0.28)],
        ],
        _ => {
            // Generic fallback: flatten the motif itself and normalize into (u in [0,1], v in [-0.48,0.48]).
            let pieces = build_motif_pieces(motif_id);
            let mut raw_polys: Vec<Vec<Point>> = Vec::new();
            let mut bb = BBox::empty();
            for p in pieces {
                match p {
                    MotifPiece::Run { path, .. } => {
                        for poly in path.flatten(0.4) {
                            for &pt in &poly {
                                bb.include(pt);
                            }
                            raw_polys.push(poly);
                        }
                    }
                    MotifPiece::Satin(rail) => {
                        let l: Vec<Point> = rail.left.flatten(0.4).into_iter().flatten().collect();
                        let r: Vec<Point> = rail.right.flatten(0.4).into_iter().flatten().collect();
                        let n = l.len().min(r.len());
                        if n >= 2 {
                            let mid: Vec<Point> = (0..n).map(|i| l[i].lerp(r[i], 0.5)).collect();
                            for &pt in &mid {
                                bb.include(pt);
                            }
                            raw_polys.push(mid);
                        }
                    }
                    MotifPiece::Fill { outer, .. } => {
                        for poly in outer.flatten(0.4) {
                            for &pt in &poly {
                                bb.include(pt);
                            }
                            raw_polys.push(poly);
                        }
                    }
                }
            }
            if bb.is_empty() || raw_polys.is_empty() {
                return vec![vec![(0.0, 0.0), (0.5, 0.45), (1.0, 0.0)]];
            }
            let cx = bb.center().x;
            let cy = bb.center().y;
            let span = bb.width().max(bb.height()).max(1.0);
            raw_polys
                .into_iter()
                .take(8)
                .map(|poly| {
                    poly.into_iter()
                        .map(|pt| {
                            let u = 0.5 + ((pt.x - cx) / span) * 0.84;
                            let v = ((pt.y - cy) / span) * 0.90;
                            (u.clamp(0.0, 1.0), v.clamp(-0.5, 0.5))
                        })
                        .collect()
                })
                .collect()
        }
    }
}
