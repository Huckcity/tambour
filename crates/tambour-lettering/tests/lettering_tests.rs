use std::collections::HashSet;

use tambour_lettering::*;
use tambour_model::*;

fn all_points_of_primitive(obj: &StitchObject) -> Vec<Point> {
    match &obj.geometry {
        ObjectGeometry::Run { path, .. } => path.flatten(0.25).into_iter().flatten().collect(),
        ObjectGeometry::Satin { rail } => {
            let mut pts: Vec<Point> = rail.left.flatten(0.25).into_iter().flatten().collect();
            pts.extend(rail.right.flatten(0.25).into_iter().flatten());
            for r in &rail.rungs {
                pts.push(r.left);
                pts.push(r.right);
            }
            pts
        }
        ObjectGeometry::Fill { outer, holes, .. } => {
            let mut pts: Vec<Point> = outer.flatten(0.25).into_iter().flatten().collect();
            for h in holes {
                pts.extend(h.flatten(0.25).into_iter().flatten());
            }
            pts
        }
        ObjectGeometry::RawStitches { points } => points.clone(),
        ObjectGeometry::Text { .. } | ObjectGeometry::Motif { .. } => {
            panic!("primitive object must not remain Text or Motif")
        }
    }
}

fn expand_doc_primitives(doc: &TambourDocument) -> Vec<StitchObject> {
    let mut out = Vec::new();
    for obj in &doc.objects {
        match &obj.geometry {
            ObjectGeometry::Text { .. } => out.extend(expand_text(obj)),
            ObjectGeometry::Motif { .. } => out.extend(expand_motif(obj)),
            _ => out.push(obj.clone()),
        }
    }
    out
}

fn bbox_of_objects(objs: &[StitchObject]) -> BBox {
    let mut b = BBox::empty();
    for o in objs {
        for p in all_points_of_primitive(o) {
            assert!(p.is_finite(), "non-finite point in object {}", o.id);
            b.include(p);
        }
    }
    b
}

/// Realistic physical stitch-count estimator matching a real tatami + satin + underlay compiler.
fn estimate_real_stitches(doc: &TambourDocument) -> usize {
    let mut total = 0usize;
    for obj in expand_doc_primitives(doc) {
        let d = obj.params.density_mm.max(0.30);
        let sl = obj.params.stitch_length_mm.max(1.2);
        match &obj.geometry {
            ObjectGeometry::Satin { rail } => {
                let l = rail.left.approx_length();
                let r = rail.right.approx_length();
                let center_len = 0.5 * (l + r);
                let top = (2.0 * center_len / d).ceil() as usize;
                let underlay = obj.params.underlay.len() * (center_len / 2.6).ceil() as usize;
                total += top + underlay + 6;
            }
            ObjectGeometry::Fill { outer, holes, .. } => {
                let area = |path: &BezierPath| -> f64 {
                    path.flatten(0.25)
                        .iter()
                        .map(|poly| {
                            let mut a = 0.0;
                            for w in poly.windows(2) {
                                a += w[0].x * w[1].y - w[1].x * w[0].y;
                            }
                            a.abs() * 0.5
                        })
                        .sum()
                };
                let net_area = (area(outer) - holes.iter().map(area).sum::<f64>()).max(0.0);
                let top = ((net_area / (d * sl)) * 1.18).ceil() as usize;
                let perim = outer.approx_length();
                let edge_ul = if obj.params.underlay.contains(&UnderlayKind::EdgeRun) {
                    (perim / 2.5).ceil() as usize
                } else {
                    0
                };
                let tatami_ul = if obj.params.underlay.contains(&UnderlayKind::Tatami) {
                    (top as f64 * 0.35).ceil() as usize
                } else {
                    0
                };
                total += top + edge_ul + tatami_ul + 6;
            }
            ObjectGeometry::Run {
                path,
                style,
                width_mm,
            } => {
                let len = path.approx_length();
                let mult = match style {
                    RunStyle::Single => 1.0,
                    RunStyle::TripleBean | RunStyle::Backstitch => 3.0,
                    RunStyle::StemStitch => 2.2,
                    RunStyle::SatinBorder => (2.0 * sl / d).max(4.0),
                    RunStyle::MotifRun => 2.5 + (*width_mm * 0.4),
                };
                total += ((len / sl) * mult).ceil() as usize + 4;
            }
            ObjectGeometry::RawStitches { points } => total += points.len(),
            ObjectGeometry::Text { .. } | ObjectGeometry::Motif { .. } => {}
        }
    }
    total
}

// ===========================================================================
// 1. THREAD CATALOG & PERCEPTUAL MATCHING TESTS
// ===========================================================================

#[test]
fn all_six_thread_brands_have_rich_authentic_catalogs() {
    let brands = [
        (ThreadBrand::MadeiraRayon40, 0.86_f32),
        (ThreadBrand::BrotherEmbroidery, 0.80_f32),
        (ThreadBrand::SulkyRayon, 0.86_f32),
        (ThreadBrand::IsacordPoly, 0.74_f32),
        (ThreadBrand::DmcCotton, 0.35_f32),
        (ThreadBrand::Gutermann, 0.86_f32),
    ];

    for (brand, expected_sheen) in brands {
        let cat = thread_catalog(brand);
        assert!(
            cat.len() >= 36,
            "{brand:?} catalog should have >= 36 colors, got {}",
            cat.len()
        );
        let mut codes = HashSet::new();
        let mut ids = HashSet::new();
        for t in &cat {
            assert_eq!(t.brand, brand);
            assert!(
                codes.insert(t.code.clone()),
                "duplicate code {} in {brand:?}",
                t.code
            );
            assert!(
                ids.insert(t.id.clone()),
                "duplicate id {} in {brand:?}",
                t.id
            );
            assert_eq!(t.hex, format!("#{:02X}{:02X}{:02X}", t.r, t.g, t.b));
            assert!(
                (t.sheen - expected_sheen).abs() < 1e-3,
                "unexpected sheen {} for {brand:?}",
                t.sheen
            );
        }
    }

    // Verify authentic Madeira & Brother codes
    let madeira_codes: HashSet<String> = thread_catalog(ThreadBrand::MadeiraRayon40)
        .into_iter()
        .map(|t| t.code)
        .collect();
    for code in [
        "1000", "1001", "1002", "1025", "1039", "1043", "1070", "1112", "1129", "1137", "1147",
        "1250", "1370",
    ] {
        assert!(
            madeira_codes.contains(code),
            "Madeira catalog missing code {code}"
        );
    }

    let brother_codes: HashSet<String> = thread_catalog(ThreadBrand::BrotherEmbroidery)
        .into_iter()
        .map(|t| t.code)
        .collect();
    for code in ["001", "900", "800", "405", "205", "513", "307", "323"] {
        assert!(
            brother_codes.contains(code),
            "Brother catalog missing code {code}"
        );
    }
}

#[test]
fn perceptual_lab_nearest_thread_matches_accurately() {
    let white = nearest_thread(ThreadBrand::BrotherEmbroidery, 255, 255, 255);
    assert_eq!(white.code, "001");

    let black = nearest_thread(ThreadBrand::BrotherEmbroidery, 15, 15, 18);
    assert_eq!(black.code, "900");

    let red = nearest_thread(ThreadBrand::BrotherEmbroidery, 200, 35, 40);
    assert_eq!(red.code, "800");

    let navy = nearest_thread(ThreadBrand::MadeiraRayon40, 27, 42, 74);
    assert_eq!(navy.code, "1043");

    let brass = nearest_thread(ThreadBrand::MadeiraRayon40, 212, 155, 66);
    assert_eq!(brass.code, "1070");

    let lav = nearest_thread(ThreadBrand::MadeiraRayon40, 132, 102, 168);
    assert_eq!(lav.code, "1112");

    let dmc_black = nearest_thread(ThreadBrand::DmcCotton, 20, 20, 20);
    assert_eq!(dmc_black.code, "310");
    assert!((dmc_black.sheen - 0.35).abs() < 1e-3);
}

// ===========================================================================
// 2. SIX DIGITIZED STITCH-COLUMN FONTS & ALL SIX ENVELOPES
// ===========================================================================

#[test]
fn all_six_fonts_expand_full_charset_and_all_envelopes() {
    let fonts = list_fonts();
    assert_eq!(fonts.len(), 6);
    let expected_ids = [
        "atelier_block",
        "belfast_serif",
        "tambour_script",
        "crest_monogram",
        "micro_run",
        "sashiko_geo",
    ];
    for id in expected_ids {
        assert!(fonts.iter().any(|f| f.id == id), "missing font id {id}");
    }

    let charset = "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789 &.,-!?·/':";
    let envelopes = [
        TextEnvelope::Straight,
        TextEnvelope::ArcUp { radius_mm: 48.0 },
        TextEnvelope::ArcDown { radius_mm: 48.0 },
        TextEnvelope::Circle { radius_mm: 52.0 },
        TextEnvelope::Wave {
            amplitude_mm: 4.0,
            cycles: 1.5,
        },
        TextEnvelope::Pennant { taper: 0.45 },
    ];

    for font in &fonts {
        let height = if font.id == "micro_run" { 6.0 } else { 14.0 };
        let full_obj = StitchObject {
            id: format!("txt_{}", font.id),
            name: font.name.clone(),
            thread_id: "t_navy".into(),
            visible: true,
            locked: false,
            group: None,
            geometry: ObjectGeometry::Text {
                text: charset.into(),
                font_id: font.id.clone(),
                height_mm: height,
                letter_spacing_mm: 1.0,
                envelope: TextEnvelope::Straight,
                origin: Point::new(0.0, 0.0),
                rotation_deg: 0.0,
                stitch_mode: TextStitchMode::Satin,
            },
            params: StitchParams::satin_default(),
        };
        let expanded = expand_text(&full_obj);
        assert!(
            expanded.len() >= 60,
            "font {} expanded too few strokes ({}) for full charset",
            font.id,
            expanded.len()
        );
        let bb = bbox_of_objects(&expanded);
        assert!(bb.width() > 20.0 && bb.height() > 2.0);

        // Verify micro_run at small height produces TripleBean runs (no satin buildup!)
        if font.id == "micro_run" {
            assert!(expanded.iter().all(|o| matches!(
                o.geometry,
                ObjectGeometry::Run {
                    style: RunStyle::TripleBean,
                    ..
                }
            )));
        }

        // Test all 6 envelopes on every font
        for (ei, &env) in envelopes.iter().enumerate() {
            let obj = StitchObject {
                id: format!("env_{}_{ei}", font.id),
                name: "Envelope Test".into(),
                thread_id: "t_gold".into(),
                visible: true,
                locked: false,
                group: None,
                geometry: ObjectGeometry::Text {
                    text: "ATELIER 2026".into(),
                    font_id: font.id.clone(),
                    height_mm: height,
                    letter_spacing_mm: 1.0,
                    envelope: env,
                    origin: Point::new(5.0, -3.0),
                    rotation_deg: 10.0,
                    stitch_mode: TextStitchMode::Satin,
                },
                params: StitchParams::satin_default(),
            };
            let subs = expand_text(&obj);
            assert!(
                !subs.is_empty(),
                "font {} envelope {:?} returned empty",
                font.id,
                env
            );
            let eb = bbox_of_objects(&subs);
            assert!(eb.width() > 5.0 && eb.height() > 2.0);
        }
    }
}

#[test]
fn text_envelopes_geometry_kerning_and_stitch_modes_behave_accurately() {
    let make_text =
        |text: &str, font: &str, env: TextEnvelope, mode: TextStitchMode| StitchObject {
            id: "t".into(),
            name: "t".into(),
            thread_id: "t_gold".into(),
            visible: true,
            locked: false,
            group: None,
            geometry: ObjectGeometry::Text {
                text: text.into(),
                font_id: font.into(),
                height_mm: 16.0,
                letter_spacing_mm: 1.0,
                envelope: env,
                origin: Point::new(0.0, 0.0),
                rotation_deg: 0.0,
                stitch_mode: mode,
            },
            params: StitchParams::satin_default(),
        };

    // ArcUp sits above origin; ArcDown sits below origin
    let up_b = bbox_of_objects(&expand_text(&make_text(
        "BELFAST",
        "belfast_serif",
        TextEnvelope::ArcUp { radius_mm: 40.0 },
        TextStitchMode::Satin,
    )));
    assert!(up_b.center().y > 25.0, "ArcUp should curve above origin");

    let down_b = bbox_of_objects(&expand_text(&make_text(
        "EST 2026",
        "belfast_serif",
        TextEnvelope::ArcDown { radius_mm: 40.0 },
        TextStitchMode::Satin,
    )));
    assert!(
        down_b.center().y < -25.0,
        "ArcDown should curve below origin"
    );

    // Pennant tapers letter height left-to-right
    let pen_objs = expand_text(&make_text(
        "HHHHHH",
        "atelier_block",
        TextEnvelope::Pennant { taper: 0.55 },
        TextStitchMode::Satin,
    ));
    let mut left_bb = BBox::empty();
    let mut right_bb = BBox::empty();
    for o in &pen_objs {
        for p in all_points_of_primitive(o) {
            if p.x < -10.0 {
                left_bb.include(p);
            } else if p.x > 10.0 {
                right_bb.include(p);
            }
        }
    }
    assert!(
        left_bb.height() > right_bb.height() * 1.25,
        "Pennant should taper height left ({}) > right ({})",
        left_bb.height(),
        right_bb.height()
    );

    // Kerning: "AV" should be narrower than "HH" despite wider individual advance of A+V
    let av_w = bbox_of_objects(&expand_text(&make_text(
        "AV",
        "atelier_block",
        TextEnvelope::Straight,
        TextStitchMode::Satin,
    )))
    .width();
    let hh_w = bbox_of_objects(&expand_text(&make_text(
        "HH",
        "atelier_block",
        TextEnvelope::Straight,
        TextStitchMode::Satin,
    )))
    .width();
    assert!(
        av_w < hh_w + 1.5,
        "AV kerning expected compact width ({av_w} vs {hh_w})"
    );

    // Crest Monogram center letter rises taller than outer letters
    let mono = expand_text(&make_text(
        "EMH",
        "crest_monogram",
        TextEnvelope::Straight,
        TextStitchMode::Satin,
    ));
    let mut mid_b = BBox::empty();
    let mut outer_b = BBox::empty();
    for o in &mono {
        for p in all_points_of_primitive(o) {
            if p.x.abs() < 4.0 {
                mid_b.include(p);
            } else if p.x.abs() > 14.0 {
                outer_b.include(p);
            }
        }
    }
    assert!(
        mid_b.height() > outer_b.height() * 1.12,
        "Crest Monogram center ({}) should rise taller than outer ({})",
        mid_b.height(),
        outer_b.height()
    );

    // Running and TripleBean stitch modes emit Run objects
    let run_single = expand_text(&make_text(
        "TEST",
        "atelier_block",
        TextEnvelope::Straight,
        TextStitchMode::Running,
    ));
    assert!(run_single.iter().all(|o| matches!(
        o.geometry,
        ObjectGeometry::Run {
            style: RunStyle::Single,
            ..
        }
    )));
    let run_bean = expand_text(&make_text(
        "TEST",
        "atelier_block",
        TextEnvelope::Straight,
        TextStitchMode::TripleBean,
    ));
    assert!(run_bean.iter().all(|o| matches!(
        o.geometry,
        ObjectGeometry::Run {
            style: RunStyle::TripleBean,
            ..
        }
    )));
}

// ===========================================================================
// 3. 38 PARAMETRIC MOTIFS & CURVED MOTIF RUNS
// ===========================================================================

#[test]
fn all_38_motifs_and_motif_runs_expand_cleanly() {
    let motifs = list_motifs();
    assert!(
        motifs.len() >= 36,
        "expected >= 36 motifs, got {}",
        motifs.len()
    );

    let categories: HashSet<&str> = motifs.iter().map(|m| m.category.as_str()).collect();
    for expected in [
        "Botanical",
        "Heraldic",
        "Frames",
        "Geometric",
        "Sashiko",
        "Craft",
    ] {
        assert!(
            categories.contains(expected),
            "missing motif category {expected}"
        );
    }

    let circle = BezierPath::circle(Point::new(0.0, 0.0), 30.0);
    let mut seen_ids = HashSet::new();
    for m in &motifs {
        assert!(seen_ids.insert(m.id.clone()), "duplicate motif id {}", m.id);
        let obj = StitchObject {
            id: format!("motif_{}", m.id),
            name: m.name.clone(),
            thread_id: "t_gold".into(),
            visible: true,
            locked: false,
            group: None,
            geometry: ObjectGeometry::Motif {
                motif_id: m.id.clone(),
                origin: Point::new(12.0, -8.0),
                scale: 1.25,
                rotation_deg: 22.0,
            },
            params: StitchParams::satin_default(),
        };
        let expanded = expand_motif(&obj);
        assert!(!expanded.is_empty(), "motif {} expanded to empty", m.id);
        let bb = bbox_of_objects(&expanded);
        assert!(
            bb.width() > 3.0 && bb.height() > 3.0,
            "motif {} has degenerate bounds {:?}",
            m.id,
            bb
        );
        // Center should track origin reasonably closely
        assert!(
            bb.center().dist(Point::new(12.0, -8.0)) < m.default_size_mm * 1.5,
            "motif {} not centered near origin",
            m.id
        );

        // Curved motif run along a circular path
        let run_polys = expand_motif_run(&circle, &m.id, 10.0, 4.0);
        assert!(
            !run_polys.is_empty(),
            "expand_motif_run returned empty for {}",
            m.id
        );
        for poly in &run_polys {
            assert!(poly.len() >= 2);
            for p in poly {
                assert!(p.is_finite());
            }
        }
    }
}

// ===========================================================================
// 4. ALL 18 HANDCRAFTED SHOWCASE PROJECTS
// ===========================================================================

#[test]
fn all_18_showcase_projects_are_complete_valid_and_within_hoops() {
    let entries = list_showcase();
    assert_eq!(entries.len(), 18, "expected all 18 showcase entries");

    let expected_slugs = [
        "espresso-cup",
        "varsity-monogram",
        "lavender-sprig",
        "atelier-crest",
        "mountain-badge",
        "honeybee-patch",
        "koi-medallion",
        "art-deco-monogram",
        "wildflower-wreath",
        "sashiko-asanoha",
        "autumn-maple",
        "nautical-anchor",
        "celtic-knot-border",
        "fox-woodcut",
        "vintage-bicycle",
        "botanical-bookmark",
        "sunset-autodigitize",
        "jacket-back-banner",
    ];

    for slug in expected_slugs {
        assert!(
            entries.iter().any(|e| e.slug == slug),
            "list_showcase missing slug {slug}"
        );
        let doc = showcase_document(slug)
            .unwrap_or_else(|| panic!("showcase_document({slug}) returned None"));

        // JSON round-trip check
        let json = doc.to_json_pretty().expect("serialize showcase doc");
        let parsed = TambourDocument::from_json(&json).expect("deserialize showcase doc");
        assert_eq!(parsed.id, slug);

        assert!(
            doc.objects.len() >= 5,
            "showcase {slug} should have rich multi-layer composition (found {} objects)",
            doc.objects.len()
        );

        // Every object's thread_id MUST exist in doc.palette
        for obj in &doc.objects {
            assert!(
                doc.thread_by_id(&obj.thread_id).is_some(),
                "showcase {slug} object {} references unknown thread_id {}",
                obj.id,
                obj.thread_id
            );
        }

        // Expand composite objects and validate all coordinates & bounds against hoop
        let expanded = expand_doc_primitives(&doc);
        assert!(
            !expanded.is_empty(),
            "showcase {slug} expanded to zero primitives"
        );
        let bb = bbox_of_objects(&expanded);
        assert!(
            bb.width() >= 30.0 && bb.height() >= 30.0,
            "showcase {slug} bounds unexpectedly tiny: {:.1}×{:.1} mm",
            bb.width(),
            bb.height()
        );

        let max_x = doc.hoop.width_mm * 0.5 + 0.5;
        let max_y = doc.hoop.height_mm * 0.5 + 0.5;
        assert!(
            bb.min_x >= -max_x && bb.max_x <= max_x && bb.min_y >= -max_y && bb.max_y <= max_y,
            "showcase {slug} exceeds its hoop {} ({}×{}): bounds x=[{:.1}, {:.1}], y=[{:.1}, {:.1}]",
            doc.hoop.id,
            doc.hoop.width_mm,
            doc.hoop.height_mm,
            bb.min_x,
            bb.max_x,
            bb.min_y,
            bb.max_y
        );

        if doc.hoop.shape == HoopShape::Round {
            let max_r = doc.hoop.width_mm * 0.5 + 0.5;
            for obj in &expanded {
                for p in all_points_of_primitive(obj) {
                    let r = p.len();
                    assert!(
                        r <= max_r,
                        "round-hoop showcase {slug} point ({:.1}, {:.1}) has r={:.1} > {:.1}",
                        p.x,
                        p.y,
                        r,
                        max_r
                    );
                }
            }
        }
    }
}

#[test]
fn showcase_signature_properties_hold() {
    // 1. espresso-cup fits in 100×100 mm and stays comfortably under 5,000-stitch free tier
    let espresso = showcase_document("espresso-cup").unwrap();
    assert_eq!(espresso.hoop.id, "100x100");
    assert_eq!(espresso.fabric, FabricType::IndigoDenim);
    let est = estimate_real_stitches(&espresso);
    assert!(
        (1_800..=4_500).contains(&est),
        "espresso-cup estimated stitch count {est} should sit safely in 1800..=4500 (< 5000 free tier)"
    );

    // 2. sashiko-asanoha uses zero Fill objects (pure Sashiko TripleBean/Single runs)
    let sashiko = showcase_document("sashiko-asanoha").unwrap();
    assert!(
        expand_doc_primitives(&sashiko)
            .iter()
            .all(|o| !matches!(o.geometry, ObjectGeometry::Fill { .. })),
        "sashiko-asanoha must have zero Fill objects"
    );

    // 3. mountain-badge & sunset-autodigitize exercise real Fill holes
    for slug in ["mountain-badge", "sunset-autodigitize"] {
        let doc = showcase_document(slug).unwrap();
        assert!(
            doc.objects.iter().any(|o| matches!(
                &o.geometry,
                ObjectGeometry::Fill { holes, .. } if !holes.is_empty()
            )),
            "{slug} should include a Fill object with cutout holes"
        );
    }

    // 4. autumn-maple uses 5 distinct tatami grain angles
    let maple = showcase_document("autumn-maple").unwrap();
    let angles: HashSet<i32> = maple
        .objects
        .iter()
        .filter(|o| matches!(o.geometry, ObjectGeometry::Fill { .. }))
        .map(|o| o.params.angle_deg.round() as i32)
        .collect();
    assert!(
        angles.len() >= 5,
        "autumn-maple should have >= 5 distinct lobe tatami angles, got {:?}",
        angles
    );

    // 5. jacket-back-banner intentionally spans ~260×170 mm to trigger Multi-Hoop Splitting on 130×180 hoops
    let banner = showcase_document("jacket-back-banner").unwrap();
    assert_eq!(banner.hoop.id, "360x260");
    let bb = bbox_of_objects(&expand_doc_primitives(&banner));
    assert!(
        bb.width() >= 230.0 && bb.width() <= 310.0,
        "jacket-back-banner width {:.1} mm should be ~260 mm for multi-hoop splitting",
        bb.width()
    );
    assert!(
        bb.height() >= 145.0 && bb.height() <= 210.0,
        "jacket-back-banner height {:.1} mm should be ~170 mm",
        bb.height()
    );
}

#[test]
fn showcase_text_inside_frame_clearances_hold() {
    let obj_bbox = |slug: &str, id: &str| -> BBox {
        let doc = showcase_document(slug).unwrap();
        let obj = doc.objects.iter().find(|o| o.id == id).unwrap();
        let prims = match &obj.geometry {
            ObjectGeometry::Text { .. } => expand_text(obj),
            ObjectGeometry::Motif { .. } => expand_motif(obj),
            _ => vec![obj.clone()],
        };
        bbox_of_objects(&prims)
    };

    // Varsity monogram A·G·B stays cleanly inside the crimson inner shield (x in ±32.5)
    let varsity_txt = obj_bbox("varsity-monogram", "monogram_main");
    assert!(varsity_txt.min_x > -31.0 && varsity_txt.max_x < 31.0);

    // Art Deco E·M·H stays cleanly inside the inner stepped diamond (hw = 45 at y=0, ~37 at y=±11)
    let deco_txt = obj_bbox("art-deco-monogram", "heirloom_monogram");
    assert!(deco_txt.min_x > -35.0 && deco_txt.max_x < 35.0);

    // Wildflower wreath 'Bloom' sits cleanly inside the r = 45 floral ring
    let bloom = obj_bbox("wildflower-wreath", "wreath_script");
    assert!(bloom.min_x > -31.0 && bloom.max_x < 31.0);

    // Nautical anchor NORTH SEA fits cleanly between the ±25.5 gold flank dashes
    let north_sea = obj_bbox("nautical-anchor", "north_sea_caption");
    assert!(north_sea.min_x > -24.0 && north_sea.max_x < 24.0);

    // Jacket-back concentric rocker banners stay clear of heraldic wings & frame arched text
    let top_txt = obj_bbox("jacket-back-banner", "top_rocker_text");
    let top_out = obj_bbox("jacket-back-banner", "top_rocker_outer");
    let top_in = obj_bbox("jacket-back-banner", "top_rocker_inner");
    assert!(top_txt.max_y < top_out.max_y - 2.0);
    assert!(top_txt.min_y > top_in.min_y + 2.0);
    assert!(
        top_in.min_y > 25.0,
        "top rocker should clear top wing feathers"
    );

    let bot_txt = obj_bbox("jacket-back-banner", "bot_rocker_text");
    let bot_out = obj_bbox("jacket-back-banner", "bot_rocker_outer");
    let bot_in = obj_bbox("jacket-back-banner", "bot_rocker_inner");
    assert!(bot_txt.min_y > bot_out.min_y + 2.0);
    assert!(bot_txt.max_y < bot_in.max_y - 2.0);
}
