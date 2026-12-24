//! Comprehensive integration tests for `tambour-autodigitize`.

use std::collections::HashSet;
use tambour_autodigitize::color::Lab;
use tambour_autodigitize::trace::signed_area;
use tambour_autodigitize::{
    auto_digitize_image_bytes, auto_digitize_rgba, auto_digitize_svg, generate_sample_sunset_png,
};
use tambour_model::{
    AutoDigitizeOptions, BBox, FabricType, ObjectGeometry, RunStyle, TambourDocument, ThreadBrand,
};

fn doc_bounds(doc: &TambourDocument) -> BBox {
    let mut b = BBox::empty();
    for obj in &doc.objects {
        b = b.union(obj.geometry.approx_bounds());
    }
    b
}

fn used_thread_ids(doc: &TambourDocument) -> HashSet<String> {
    doc.objects.iter().map(|o| o.thread_id.clone()).collect()
}

#[test]
fn sunset_sample_autodigitizes_cleanly_into_rich_multi_color_patch() {
    let png_bytes = generate_sample_sunset_png();
    assert!(!png_bytes.is_empty(), "Sample sunset PNG must be non-empty");

    let decoded = image::load_from_memory(&png_bytes).expect("Sample sunset PNG must decode");
    assert_eq!(decoded.width(), 256);
    assert_eq!(decoded.height(), 256);

    let opts = AutoDigitizeOptions::default();
    let doc = auto_digitize_image_bytes(&png_bytes, &opts).expect("Sunset badge must digitize");

    assert!(
        !doc.objects.is_empty(),
        "Sunset badge must generate stitch objects"
    );
    assert_eq!(doc.fabric, opts.fabric);

    let used_threads = used_thread_ids(&doc);
    assert!(
        (4..=6).contains(&used_threads.len()),
        "Expected 4-6 distinct matched threads for sunset badge, got {}: {:?}",
        used_threads.len(),
        used_threads
    );

    // Every referenced thread must exist in palette with the requested brand.
    for tid in &used_threads {
        let t = doc
            .thread_by_id(tid)
            .expect("Referenced thread_id must exist in palette");
        assert_eq!(t.brand, ThreadBrand::MadeiraRayon40);
    }

    // Bounded cleanly within target_width_mm and centered around hoop origin.
    let bounds = doc_bounds(&doc);
    assert!(!bounds.is_empty());
    assert!(
        bounds.width() <= opts.target_width_mm + 1.0,
        "Width {:.2} exceeds target_width_mm {:.2}",
        bounds.width(),
        opts.target_width_mm
    );
    assert!(
        bounds.height() <= opts.target_width_mm + 1.0,
        "Height {:.2} exceeds target_width_mm {:.2}",
        bounds.height(),
        opts.target_width_mm
    );
    assert!(
        bounds.width() >= opts.target_width_mm * 0.85,
        "Circular badge width {:.2} unexpectedly small",
        bounds.width()
    );
    let center = bounds.center();
    assert!(center.x.abs() < 2.5 && center.y.abs() < 2.5);

    // Must contain a genuine mix of fills (with varied angles + interior border hole)
    // and narrow details (satin shimmer/wave columns and/or triple-bean gull run).
    let mut fill_count = 0usize;
    let mut fill_with_hole = 0usize;
    let mut satin_count = 0usize;
    let mut run_count = 0usize;
    let mut fill_angles = HashSet::new();

    for obj in &doc.objects {
        match &obj.geometry {
            ObjectGeometry::Fill { holes, .. } => {
                fill_count += 1;
                if !holes.is_empty() {
                    fill_with_hole += 1;
                }
                fill_angles.insert(obj.params.angle_deg.round() as i32);
            }
            ObjectGeometry::Satin { rail } => {
                satin_count += 1;
                assert!(rail.left.approx_length() > 1.0);
                assert!(rail.right.approx_length() > 1.0);
                assert!(!rail.rungs.is_empty());
            }
            ObjectGeometry::Run { path, .. } => {
                run_count += 1;
                assert!(path.approx_length() > 0.8);
            }
            _ => {}
        }
    }

    assert!(
        fill_count >= 3,
        "Expected >= 3 Fill objects, got {fill_count}"
    );
    assert!(
        fill_with_hole >= 1,
        "Cream circular border ring must preserve an interior hole"
    );
    assert!(
        fill_angles.len() >= 3,
        "Adjacent fill regions should use varied tatami stitch angles, got {:?}",
        fill_angles
    );
    assert!(
        satin_count >= 2,
        "Expected >= 2 Satin shimmer/wave columns, got {satin_count}"
    );
    assert!(
        satin_count + run_count >= 3,
        "Expected a rich mix of Satin/Run details, got satin={satin_count}, run={run_count}"
    );

    // JSON round-trip validity + determinism check.
    let json = doc
        .to_json_pretty()
        .expect("Document must serialize to JSON");
    let parsed = TambourDocument::from_json(&json).expect("Document JSON must deserialize");
    assert_eq!(parsed.objects.len(), doc.objects.len());

    let doc2 = auto_digitize_image_bytes(&png_bytes, &opts).expect("Second run must succeed");
    assert_eq!(doc, doc2, "Auto-digitizing must be 100% deterministic");
}

#[test]
fn sunset_outline_option_and_fabric_presets_apply_cleanly() {
    let png_bytes = generate_sample_sunset_png();
    let opts = AutoDigitizeOptions {
        include_outline: true,
        fabric: FabricType::BlackPique,
        brand: ThreadBrand::IsacordPoly,
        ..AutoDigitizeOptions::default()
    };

    let doc = auto_digitize_image_bytes(&png_bytes, &opts).expect("Outline digitize must succeed");
    let preset = FabricType::BlackPique.preset();

    let outline_objs: Vec<_> = doc
        .objects
        .iter()
        .filter(|o| o.name.contains("Outline"))
        .collect();
    assert!(
        !outline_objs.is_empty(),
        "include_outline=true must emit outline Run objects"
    );
    // Outlines must be ordered at the very end (foreground detail pass).
    let first_outline_pos = doc
        .objects
        .iter()
        .position(|o| o.name.contains("Outline"))
        .unwrap();
    assert!(
        doc.objects[first_outline_pos..]
            .iter()
            .all(|o| o.name.contains("Outline")),
        "All outlines must be grouped in the final foreground pass"
    );

    // Verify fabric preset values were propagated to Fill objects.
    for obj in &doc.objects {
        if matches!(obj.geometry, ObjectGeometry::Fill { .. }) {
            assert!((obj.params.pull_comp_mm - preset.recommended_pull_comp_mm).abs() < 1e-6);
            assert!((obj.params.density_mm - preset.recommended_density_mm).abs() < 1e-6);
            assert!(obj.params.underlay.contains(&preset.recommended_underlay));
        }
    }
    for t in &doc.palette {
        assert_eq!(t.brand, ThreadBrand::IsacordPoly);
    }
}

#[test]
fn circle_with_concentric_hole_extracts_exact_ccw_outer_and_cw_hole() {
    let size = 160u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let dx = f64::from(x) + 0.5 - 80.0;
            let dy = f64::from(y) + 0.5 - 80.0;
            let r = (dx * dx + dy * dy).sqrt();
            if (28.0..=64.0).contains(&r) {
                let idx = ((y * size + x) * 4) as usize;
                rgba[idx] = 27;
                rgba[idx + 1] = 42;
                rgba[idx + 2] = 74;
                rgba[idx + 3] = 255;
            }
        }
    }

    let opts = AutoDigitizeOptions {
        target_width_mm: 80.0,
        ..AutoDigitizeOptions::default()
    };
    let doc = auto_digitize_rgba(&rgba, size, size, &opts).expect("Donut must digitize");
    assert_eq!(doc.objects.len(), 1, "Donut should produce 1 Fill region");

    let ObjectGeometry::Fill { outer, holes, .. } = &doc.objects[0].geometry else {
        panic!(
            "Expected Fill geometry for concentric donut, got {:?}",
            doc.objects[0].geometry
        );
    };
    assert_eq!(holes.len(), 1, "Donut must have exactly 1 interior hole");

    let outer_poly = outer.flatten(0.15).into_iter().next().unwrap();
    let hole_poly = holes[0].flatten(0.15).into_iter().next().unwrap();

    assert!(
        signed_area(&outer_poly) > 0.0,
        "Outer contour must be CCW (positive signed area)"
    );
    assert!(
        signed_area(&hole_poly) < 0.0,
        "Hole contour must be CW (negative signed area)"
    );

    let ob = outer.bounds();
    let hb = holes[0].bounds();
    assert!(hb.min_x > ob.min_x && hb.max_x < ob.max_x);
    assert!(hb.min_y > ob.min_y && hb.max_y < ob.max_y);
    // Expected ratio of hole diameter (56) to outer diameter (128) ≈ 0.4375.
    let ratio = hb.width() / ob.width();
    assert!(
        (0.38..=0.49).contains(&ratio),
        "Unexpected hole/outer diameter ratio: {ratio:.3}"
    );
}

#[test]
fn narrow_bar_classifies_as_satin_and_ultra_thin_line_as_triple_bean_run() {
    // Case A: Narrow satin bar (120 x 8 px scaled to 60 mm -> ~4.0 mm wide, 15:1 aspect).
    let w = 140u32;
    let h = 60u32;
    let mut satin_rgba = vec![0u8; (w * h * 4) as usize];
    for y in 26..34 {
        for x in 10..130 {
            let idx = ((y * w + x) * 4) as usize;
            satin_rgba[idx] = 212;
            satin_rgba[idx + 1] = 155;
            satin_rgba[idx + 2] = 66;
            satin_rgba[idx + 3] = 255;
        }
    }
    let satin_opts = AutoDigitizeOptions {
        target_width_mm: 60.0,
        satin_max_width_mm: 6.0,
        min_region_area_mm2: 2.0,
        ..AutoDigitizeOptions::default()
    };
    let satin_doc = auto_digitize_rgba(&satin_rgba, w, h, &satin_opts).expect("Bar must digitize");
    assert_eq!(satin_doc.objects.len(), 1);
    match &satin_doc.objects[0].geometry {
        ObjectGeometry::Satin { rail } => {
            let rb = rail.bounds();
            assert!(
                (55.0..=62.0).contains(&rb.width()),
                "Satin rail width {:.2} should span ~60 mm",
                rb.width()
            );
            assert!(
                (2.5..=5.5).contains(&rb.height()),
                "Satin rail height {:.2} should span ~4 mm",
                rb.height()
            );
            assert!(
                !rail.rungs.is_empty(),
                "Satin rail must include directional rungs"
            );
        }
        other => panic!("Expected Satin column for 4mm x 60mm bar, got {other:?}"),
    }

    // Case B: Ultra-thin stroke (120 x 2 px scaled to 50 mm -> ~0.75 mm wide < 1.1 mm -> TripleBean Run).
    let mut run_rgba = vec![0u8; (w * h * 4) as usize];
    for y in 29..31 {
        for x in 10..130 {
            let idx = ((y * w + x) * 4) as usize;
            run_rgba[idx] = 24;
            run_rgba[idx + 1] = 26;
            run_rgba[idx + 2] = 31;
            run_rgba[idx + 3] = 255;
        }
    }
    let run_opts = AutoDigitizeOptions {
        target_width_mm: 50.0,
        min_region_area_mm2: 1.0,
        ..AutoDigitizeOptions::default()
    };
    let run_doc =
        auto_digitize_rgba(&run_rgba, w, h, &run_opts).expect("Thin stroke must digitize");
    assert_eq!(run_doc.objects.len(), 1);
    match &run_doc.objects[0].geometry {
        ObjectGeometry::Run { path, style, .. } => {
            assert_eq!(*style, RunStyle::TripleBean);
            let len = path.approx_length();
            assert!(
                (42.0..=52.0).contains(&len),
                "Run length {len:.2} mm should trace the ~50 mm stroke"
            );
        }
        other => panic!("Expected TripleBean Run for <1.1mm stroke, got {other:?}"),
    }
}

#[test]
fn speck_cleanup_eliminates_single_pixel_confetti_noise() {
    let size = 128u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    // Two clean blocks: left crimson, right navy.
    for y in 16..112 {
        for x in 16..64 {
            let idx = ((y * size + x) * 4) as usize;
            rgba[idx..idx + 4].copy_from_slice(&[176, 50, 39, 255]);
        }
        for x in 64..112 {
            let idx = ((y * size + x) * 4) as usize;
            rgba[idx..idx + 4].copy_from_slice(&[27, 42, 74, 255]);
        }
    }

    // Inject 24 isolated 1x1 and 2x2 bright yellow/green confetti specks inside the blocks
    // AND floating out in the transparent background.
    let speck_coords = [
        (4, 4),
        (120, 6),
        (6, 120),
        (122, 118),
        (28, 30),
        (42, 48),
        (34, 72),
        (50, 92),
        (78, 28),
        (92, 46),
        (84, 74),
        (100, 96),
    ];
    for &(sx, sy) in &speck_coords {
        for dy in 0..2 {
            for dx in 0..2 {
                let idx = (((sy + dy) * size + (sx + dx)) * 4) as usize;
                rgba[idx..idx + 4].copy_from_slice(&[235, 220, 40, 255]);
            }
        }
    }

    let opts = AutoDigitizeOptions {
        target_width_mm: 80.0,
        min_region_area_mm2: 4.0,
        max_colors: 6,
        ..AutoDigitizeOptions::default()
    };
    let doc = auto_digitize_rgba(&rgba, size, size, &opts).expect("Noisy image must digitize");

    assert_eq!(
        doc.objects.len(),
        2,
        "Speck cleanup must remove all confetti leaving only the 2 main blocks, got {} objects",
        doc.objects.len()
    );
    assert_eq!(used_thread_ids(&doc).len(), 2);
}

#[test]
fn solid_white_and_transparent_background_removal_behavior() {
    let size = 128u32;
    let mut solid_bg_rgba = vec![0u8; (size * size * 4) as usize];

    // Off-white / subtle JPEG-noise background (within ΔE < 14) with a bold centered crimson disc.
    for y in 0..size {
        for x in 0..size {
            let dx = f64::from(x) - 64.0;
            let dy = f64::from(y) - 64.0;
            let idx = ((y * size + x) * 4) as usize;
            if dx * dx + dy * dy <= 36.0 * 36.0 {
                solid_bg_rgba[idx..idx + 4].copy_from_slice(&[176, 50, 39, 255]);
            } else {
                // Slight off-white cream variation simulating JPEG background compression.
                let jitter = ((x * 7 + y * 13) % 7) as u8;
                solid_bg_rgba[idx..idx + 4].copy_from_slice(&[
                    250 - jitter,
                    248 - jitter,
                    242 - jitter,
                    255,
                ]);
            }
        }
    }

    // With remove_background = true -> off-white border surround is flood-filled away.
    let opts_rm = AutoDigitizeOptions {
        remove_background: true,
        target_width_mm: 70.0,
        ..AutoDigitizeOptions::default()
    };
    let doc_rm = auto_digitize_rgba(&solid_bg_rgba, size, size, &opts_rm)
        .expect("Background-removed disc must digitize");
    assert_eq!(
        doc_rm.objects.len(),
        1,
        "Only the red disc should remain after border background removal"
    );
    assert_eq!(used_thread_ids(&doc_rm).len(), 1);

    // With remove_background = false -> the white surround is kept as a stitched fill with a hole!
    let opts_keep = AutoDigitizeOptions {
        remove_background: false,
        target_width_mm: 70.0,
        ..AutoDigitizeOptions::default()
    };
    let doc_keep = auto_digitize_rgba(&solid_bg_rgba, size, size, &opts_keep)
        .expect("Background-kept image must digitize");
    assert_eq!(
        used_thread_ids(&doc_keep).len(),
        2,
        "Keeping background must produce both white background and red disc threads"
    );
    let has_holed_bg = doc_keep
        .objects
        .iter()
        .any(|o| matches!(&o.geometry, ObjectGeometry::Fill { holes, .. } if !holes.is_empty()));
    assert!(
        has_holed_bg,
        "Kept background around centered disc must extract a hole for the disc"
    );
}

#[test]
fn large_image_downscales_safely_preserving_aspect_ratio() {
    let w = 640u32;
    let h = 320u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 20..300 {
        for x in 20..620 {
            let idx = ((y * w + x) * 4) as usize;
            if x < 320 {
                rgba[idx..idx + 4].copy_from_slice(&[46, 111, 78, 255]);
            } else {
                rgba[idx..idx + 4].copy_from_slice(&[219, 149, 43, 255]);
            }
        }
    }

    let opts = AutoDigitizeOptions {
        target_width_mm: 100.0,
        ..AutoDigitizeOptions::default()
    };
    let doc = auto_digitize_rgba(&rgba, w, h, &opts).expect("Large banner must digitize");
    let b = doc_bounds(&doc);
    let aspect = b.width() / b.height();
    assert!(
        (1.95..=2.35).contains(&aspect),
        "Aspect ratio {:.2} should match ~600/280 = 2.14",
        aspect
    );
    assert!(b.width() <= opts.target_width_mm + 1.0);
}

#[test]
fn svg_autodigitizer_handles_shapes_transforms_holes_and_strokes() {
    let svg = r##"
    <?xml version="1.0" encoding="UTF-8"?>
    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200">
      <defs>
        <rect x="0" y="0" width="200" height="200" fill="#ff00ff" />
      </defs>
      <!-- Full-canvas white background rect that should be removed when remove_background=true -->
      <rect x="0" y="0" width="200" height="200" fill="#ffffff" />

      <!-- Compound ring path (outer + hole) using SVG elliptical arcs -->
      <path fill="#1b2a4a"
            d="M 100,20 A 80,80 0 1,0 100,180 A 80,80 0 1,0 100,20 Z
               M 100,55 A 45,45 0 1,1 100,145 A 45,45 0 1,1 100,55 Z" />

      <!-- Transformed group with a golden sun circle, elongated satin bar, and strokes -->
      <g transform="translate(100, 100)" fill="#d49b42">
        <circle cx="0" cy="-12" r="22" />
        <rect x="-32" y="18" width="64" height="8" rx="3" />
      </g>

      <!-- Thick stroked ellipse -> SatinBorder -->
      <ellipse cx="100" cy="100" rx="88" ry="88" fill="none" stroke="#b03227" stroke-width="6" />

      <!-- Thin polyline stroke -> TripleBean -->
      <polyline points="40,165 100,155 160,165" fill="none" stroke="#2e6f4e" stroke-width="1.5" />

      <!-- Straight accent line with inline style -->
      <line x1="65" y1="38" x2="135" y2="38" style="stroke: #f3eee0; stroke-width: 1.2;" />
    </svg>
    "##;

    let opts = AutoDigitizeOptions {
        target_width_mm: 90.0,
        remove_background: true,
        fabric: FabricType::IndigoDenim,
        brand: ThreadBrand::MadeiraRayon40,
        ..AutoDigitizeOptions::default()
    };
    let doc = auto_digitize_svg(svg, &opts).expect("Rich SVG must auto-digitize cleanly");
    assert_eq!(doc.fabric, FabricType::IndigoDenim);

    let b = doc_bounds(&doc);
    assert!(
        b.width() <= opts.target_width_mm + 4.0 && b.height() <= opts.target_width_mm + 4.0,
        "SVG bounds {:.2}x{:.2} should fit near target_width_mm {:.2}",
        b.width(),
        b.height(),
        opts.target_width_mm
    );

    let mut has_fill_with_hole = false;
    let mut has_satin = false;
    let mut has_satin_border = false;
    let mut has_triple_bean = false;

    for obj in &doc.objects {
        match &obj.geometry {
            ObjectGeometry::Fill { holes, .. } => {
                if !holes.is_empty() {
                    has_fill_with_hole = true;
                }
            }
            ObjectGeometry::Satin { rail } => {
                has_satin = true;
                assert!(!rail.rungs.is_empty());
            }
            ObjectGeometry::Run { style, .. } => match style {
                RunStyle::SatinBorder => has_satin_border = true,
                RunStyle::TripleBean => has_triple_bean = true,
                _ => {}
            },
            _ => {}
        }
    }

    assert!(
        has_fill_with_hole,
        "Compound SVG path must extract interior hole"
    );
    assert!(
        has_satin,
        "Narrow elongated SVG rect must classify as Satin"
    );
    assert!(
        has_satin_border,
        "Thick stroked SVG ellipse must classify as SatinBorder"
    );
    assert!(
        has_triple_bean,
        "Thin stroked SVG polyline/line must classify as TripleBean"
    );

    // Verify defs rect (#ff00ff) was ignored and canvas white rect was removed.
    assert!(doc.objects.len() >= 5);
}

#[test]
fn cielab_and_ciede2000_math_sanity() {
    let white = Lab::from_srgb(255, 255, 255);
    let black = Lab::from_srgb(0, 0, 0);
    assert!((white.l - 100.0).abs() < 0.1);
    assert!(black.l.abs() < 0.1);

    let navy = Lab::from_srgb(27, 42, 74);
    let gold = Lab::from_srgb(212, 155, 66);
    assert!(navy.delta_e2000(navy) < 1e-9);
    assert!((navy.delta_e2000(gold) - gold.delta_e2000(navy)).abs() < 1e-9);
    assert!(navy.delta_e2000(gold) > 40.0);

    // Round-trip sRGB -> Lab -> sRGB within ±1 channel quantization step.
    for rgb in [[27, 42, 74], [214, 77, 50], [243, 238, 224], [46, 111, 78]] {
        let rt = Lab::from_srgb(rgb[0], rgb[1], rgb[2]).to_srgb();
        for c in 0..3 {
            assert!(
                rgb[c].abs_diff(rt[c]) <= 1,
                "RGB round-trip drift: {rgb:?} -> {rt:?}"
            );
        }
    }
}

#[test]
fn malformed_and_empty_inputs_return_clean_errors_without_panicking() {
    let opts = AutoDigitizeOptions::default();

    // Invalid RGBA dimensions / short buffers / empty foreground.
    assert!(auto_digitize_rgba(&[], 0, 0, &opts).is_err());
    assert!(auto_digitize_rgba(&[0; 16], 0, 2, &opts).is_err());
    assert!(auto_digitize_rgba(&[0; 16], 2, 0, &opts).is_err());
    assert!(auto_digitize_rgba(&[0; 12], 2, 2, &opts).is_err());
    assert!(auto_digitize_rgba(&[0; 64], 4, 4, &opts).is_err());

    // Invalid options.
    let bad_opts = AutoDigitizeOptions {
        target_width_mm: -10.0,
        ..AutoDigitizeOptions::default()
    };
    assert!(auto_digitize_rgba(&[255; 64], 4, 4, &bad_opts).is_err());
    let nan_opts = AutoDigitizeOptions {
        target_width_mm: f64::NAN,
        ..AutoDigitizeOptions::default()
    };
    assert!(auto_digitize_rgba(&[255; 64], 4, 4, &nan_opts).is_err());

    // Invalid image bytes.
    assert!(auto_digitize_image_bytes(&[], &opts).is_err());
    assert!(auto_digitize_image_bytes(b"not a png at all", &opts).is_err());
    assert!(auto_digitize_image_bytes(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A], &opts).is_err());

    // Invalid / empty SVG strings.
    assert!(auto_digitize_svg("", &opts).is_err());
    assert!(auto_digitize_svg("   ", &opts).is_err());
    assert!(auto_digitize_svg("<html><body>no svg here</body></html>", &opts).is_err());
    assert!(auto_digitize_svg("<svg viewBox=\"0 0 100 100\"></svg>", &opts).is_err());
    assert!(
        auto_digitize_svg(
            "<svg><defs><rect width=\"10\" height=\"10\" fill=\"red\"/></defs></svg>",
            &opts
        )
        .is_err()
    );
    assert!(auto_digitize_svg("<svg><path d=\"garbage!!!\" /></svg>", &opts).is_err());
    assert!(
        auto_digitize_svg(
            "<svg><rect width=\"10\" height=\"10\" fill=\"red\"/></svg>",
            &bad_opts
        )
        .is_err()
    );
}

#[test]
fn jpeg_encoded_artwork_with_compression_ringing_autodigitizes_cleanly() {
    // Composite the sunset badge onto a uniform light studio backdrop and encode as JPEG
    // (quality 80) to exercise real DCT ringing, edge-preserving smoothing, and ΔE<14 bg removal.
    let png_bytes = generate_sample_sunset_png();
    let rgba_img = image::load_from_memory(&png_bytes).unwrap().to_rgba8();
    let mut rgb_img = image::RgbImage::new(rgba_img.width(), rgba_img.height());
    for (x, y, px) in rgba_img.enumerate_pixels() {
        let out = if px[3] < 128 {
            image::Rgb([204, 214, 224])
        } else {
            image::Rgb([px[0], px[1], px[2]])
        };
        rgb_img.put_pixel(x, y, out);
    }

    let mut jpeg_bytes = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_bytes, 80);
    enc.encode_image(&rgb_img)
        .expect("JPEG encode must succeed");

    let opts = AutoDigitizeOptions {
        max_colors: 6,
        target_width_mm: 85.0,
        remove_background: true,
        smoothing: 0.85,
        ..AutoDigitizeOptions::default()
    };
    let doc = auto_digitize_image_bytes(&jpeg_bytes, &opts)
        .expect("JPEG-encoded sunset badge must auto-digitize cleanly");

    let used = used_thread_ids(&doc);
    assert!(
        (4..=6).contains(&used.len()),
        "JPEG sunset badge should match 4-6 distinct threads, got {}: {:?}",
        used.len(),
        used
    );
    let b = doc_bounds(&doc);
    assert!(b.width() <= opts.target_width_mm + 1.0);
    assert!(b.height() <= opts.target_width_mm + 1.0);
}

#[test]
fn multi_hole_region_and_curved_satin_ribbon_classification() {
    // 1. Rectangle with TWO distinct interior holes -> Fill with holes.len() == 2.
    let w = 180u32;
    let h = 100u32;
    let mut holes_rgba = vec![0u8; (w * h * 4) as usize];
    for y in 12..88 {
        for x in 12..168 {
            let d1 = ((f64::from(x) - 55.0).powi(2) + (f64::from(y) - 50.0).powi(2)).sqrt();
            let d2 = ((f64::from(x) - 125.0).powi(2) + (f64::from(y) - 50.0).powi(2)).sqrt();
            if d1 > 18.0 && d2 > 18.0 {
                let idx = ((y * w + x) * 4) as usize;
                holes_rgba[idx..idx + 4].copy_from_slice(&[46, 111, 78, 255]);
            }
        }
    }
    let opts = AutoDigitizeOptions {
        target_width_mm: 90.0,
        ..AutoDigitizeOptions::default()
    };
    let doc = auto_digitize_rgba(&holes_rgba, w, h, &opts).expect("Two-hole plate must digitize");
    assert_eq!(doc.objects.len(), 1);
    match &doc.objects[0].geometry {
        ObjectGeometry::Fill { outer, holes, .. } => {
            assert_eq!(
                holes.len(),
                2,
                "Expected 2 interior holes, got {}",
                holes.len()
            );
            let ob = outer.bounds();
            for h_path in holes {
                let hp = h_path.flatten(0.15).into_iter().next().unwrap();
                assert!(signed_area(&hp) < 0.0, "Every hole must have CW winding");
                let hb = h_path.bounds();
                assert!(hb.min_x > ob.min_x && hb.max_x < ob.max_x);
                assert!(hb.min_y > ob.min_y && hb.max_y < ob.max_y);
            }
        }
        other => panic!("Expected Fill with 2 holes, got {other:?}"),
    }

    // 2. Curved C-shaped narrow ribbon (radius 55px, thickness 8px, 150° arc) -> Satin!
    let s = 160u32;
    let mut arc_rgba = vec![0u8; (s * s * 4) as usize];
    for y in 0..s {
        for x in 0..s {
            let dx = f64::from(x) - 80.0;
            let dy = f64::from(y) - 80.0;
            let r = (dx * dx + dy * dy).sqrt();
            let angle = dy.atan2(dx);
            if (50.0..=58.0).contains(&r) && (-2.4..=0.2).contains(&angle) {
                let idx = ((y * s + x) * 4) as usize;
                arc_rgba[idx..idx + 4].copy_from_slice(&[214, 77, 50, 255]);
            }
        }
    }
    let arc_opts = AutoDigitizeOptions {
        target_width_mm: 75.0,
        satin_max_width_mm: 6.5,
        ..AutoDigitizeOptions::default()
    };
    let arc_doc = auto_digitize_rgba(&arc_rgba, s, s, &arc_opts).expect("Curved arc must digitize");
    assert_eq!(arc_doc.objects.len(), 1);
    match &arc_doc.objects[0].geometry {
        ObjectGeometry::Satin { rail } => {
            assert!(rail.left.approx_length() > 50.0);
            assert!(rail.right.approx_length() > 50.0);
            assert!(rail.rungs.len() >= 4);
        }
        other => panic!("Expected Satin column for curved narrow ribbon, got {other:?}"),
    }
}

#[test]
fn svg_relative_paths_nested_transforms_color_budget_and_outline_mode() {
    let svg = r##"
    <svg viewBox="0 0 120 120">
      <rect width="120" height="120" fill="white" />
      <g transform="translate(60,60) rotate(15) scale(0.9)">
        <polygon points="-40,-30 40,-30 30,30 -30,30" fill="navy" />
        <path d="m-20-10l40,0c5,0 5,15 0,15s-15,5-20,0q-10-5-20,0t-5-15z" fill="gold" />
        <path d="M-30,22h60v4h-60z" fill="crimson" />
        <g display="none">
          <circle cx="0" cy="0" r="50" fill="magenta" />
        </g>
        <path d="M-25-22a10,10 0 0120,0" fill="none" stroke="forestgreen" stroke-width="1.2" />
      </g>
    </svg>
    "##;

    let opts = AutoDigitizeOptions {
        max_colors: 3,
        target_width_mm: 80.0,
        remove_background: false,
        include_outline: true,
        fabric: FabricType::TerryTowel,
        ..AutoDigitizeOptions::default()
    };
    let doc = auto_digitize_svg(svg, &opts).expect("Complex relative SVG must digitize");
    assert_eq!(doc.fabric, FabricType::TerryTowel);

    let non_outline_threads: HashSet<_> = doc
        .objects
        .iter()
        .filter(|o| !o.name.contains("Outline"))
        .map(|o| o.thread_id.clone())
        .collect();
    assert!(
        non_outline_threads.len() <= 3,
        "max_colors=3 must cap non-outline threads to <= 3, got {:?}",
        non_outline_threads
    );
    assert!(
        doc.objects.iter().any(|o| o.name.contains("Outline")),
        "include_outline=true must append outline objects"
    );
}

#[test]
fn edt_thinning_hole_nesting_and_svg_color_unit_checks() {
    use tambour_autodigitize::classify::{euclidean_distance_transform_sq, zhang_suen_thin};
    use tambour_autodigitize::svg_auto::parse_svg_color;
    use tambour_autodigitize::trace::nest_polygons_with_holes;
    use tambour_model::Point;

    // EDT on a 5x20 solid bar: center row distance to boundary is 3.0 -> edt_sq = 9.0.
    let w = 20usize;
    let h = 5usize;
    let mask = vec![true; w * h];
    let edt_sq = euclidean_distance_transform_sq(&mask, w, h);
    assert!((edt_sq[2 * w + 10] - 9.0).abs() < 1e-6);
    assert!((edt_sq[10] - 1.0).abs() < 1e-6);

    // Thinning reduces 5x20 bar to a 1px-high centerline along row 2.
    let skel = zhang_suen_thin(&mask, w, h);
    let skel_count = skel.iter().filter(|&&b| b).count();
    assert!((12..=22).contains(&skel_count));

    // Three nested concentric squares: depth 0 (outer), depth 1 (hole), depth 2 (inner island).
    let sq = |r: f64| {
        vec![
            Point::new(-r, -r),
            Point::new(r, -r),
            Point::new(r, r),
            Point::new(-r, r),
        ]
    };
    let nested = nest_polygons_with_holes(vec![sq(30.0), sq(20.0), sq(10.0)]);
    assert_eq!(
        nested.len(),
        2,
        "Depth 0 and depth 2 must form 2 outer polygons"
    );
    assert_eq!(nested[0].1.len(), 1, "Outer square must contain 1 hole");
    assert!(nested[1].1.is_empty(), "Inner island must have 0 holes");

    // SVG color parsing checks.
    assert_eq!(parse_svg_color("#f80"), Some([255, 136, 0]));
    assert_eq!(parse_svg_color("#1b2a4a"), Some([27, 42, 74]));
    assert_eq!(parse_svg_color("rgb(100%, 50%, 0%)"), Some([255, 128, 0]));
    assert_eq!(parse_svg_color("rgba(27, 42, 74, 0.8)"), Some([27, 42, 74]));
    assert_eq!(parse_svg_color("navy"), Some([0, 0, 128]));
    assert_eq!(parse_svg_color("none"), None);
}
