//! Comprehensive round-trip, spec-compliance, visual-output, and hostile-input tests
//! for `tambour-formats`.

use tambour_formats::common::build_compiled_plan;
use tambour_formats::dst::{DST_HEADER_LEN, decode_dst_record, encode_dst_record};
use tambour_formats::jef::JEF_FIXED_HEADER_LEN;
use tambour_formats::{
    DefaultFormatCodec, decode_machine, encode_machine, export_svg, import_svg_paths,
    plan_to_document, render_operator_pdf, render_preview_png,
};
use tambour_model::{
    CompiledPlan, CompiledStitch, DiagnosticWarning, FabricType, FormatCodec, HoopShape, HoopSpec,
    MachineFormat, ObjectGeometry, Point, RunStyle, ThreadBrand, ThreadColor, WarningSeverity,
};

/// Build a rich multi-color embroidery plan with satin columns, tatami-like fill rows,
/// underlay stitches, explicit trims, color changes, and >25 mm long jumps across all 4 quadrants.
fn build_rich_test_plan() -> CompiledPlan {
    let palette = vec![
        ThreadColor::new(
            "t_navy",
            ThreadBrand::MadeiraRayon40,
            "1043",
            "Midnight Navy",
            27,
            42,
            74,
        ),
        ThreadColor::new(
            "t_gold",
            ThreadBrand::MadeiraRayon40,
            "1070",
            "Raw Brass Gold",
            212,
            155,
            66,
        ),
        ThreadColor::new(
            "t_crimson",
            ThreadBrand::MadeiraRayon40,
            "1147",
            "Atelier Crimson",
            176,
            50,
            39,
        ),
        ThreadColor::new(
            "t_forest",
            ThreadBrand::MadeiraRayon40,
            "1370",
            "Pine Forest",
            46,
            111,
            78,
        ),
    ];

    let mut stitches: Vec<CompiledStitch> = Vec::new();

    // Stop 0 (Midnight Navy): Underlay + Tatami square in bottom-left quadrant (-32..-10, -28..-8)
    for row in 0..8 {
        let y = -28.0 + row as f64 * 2.5;
        let (x0, x1) = if row % 2 == 0 {
            (-32.0, -10.0)
        } else {
            (-10.0, -32.0)
        };
        for step in 0..=6 {
            let t = step as f64 / 6.0;
            stitches.push(CompiledStitch::normal(
                x0 + (x1 - x0) * t,
                y,
                Some(0),
                row < 2,
            ));
        }
    }

    // Explicit trim + long jump (> 35 mm!) to top-right quadrant (+24, +18)
    stitches.push(CompiledStitch::trim(-10.0, -10.5, Some(0)));
    stitches.push(CompiledStitch::jump(24.0, 18.0, Some(0)));
    // Small satin accent bar in top-right quadrant
    for i in 0..16 {
        let x = 24.0 + (i as f64) * 0.5;
        let y = if i % 2 == 0 { 18.0 } else { 25.0 };
        stitches.push(CompiledStitch::normal(x, y, Some(0), false));
    }

    // Stop 1 (Raw Brass Gold): Satin medallion ring centered around (0, 0), radius ~18 mm
    stitches.push(CompiledStitch::color_change(18.0, 0.0, 1));
    stitches.push(CompiledStitch::jump(16.0, 0.0, Some(1)));
    let ring_steps = 72;
    for i in 0..=ring_steps {
        let a = (i as f64 / ring_steps as f64) * std::f64::consts::TAU;
        let r = if i % 2 == 0 { 16.0 } else { 20.0 };
        stitches.push(CompiledStitch::normal(
            r * a.cos(),
            r * a.sin(),
            Some(1),
            false,
        ));
    }

    // Stop 2 (Atelier Crimson): 4-petal botanical rosette centered at (0, 0)
    stitches.push(CompiledStitch::color_change(0.0, 0.0, 2));
    stitches.push(CompiledStitch::jump(0.0, 0.0, Some(2)));
    for petal in 0..4 {
        let base_a = petal as f64 * std::f64::consts::FRAC_PI_2;
        for step in 0..24 {
            let t = step as f64 / 23.0;
            let a = base_a + (t - 0.5) * 0.85;
            let r = 13.0 * (t * std::f64::consts::PI).sin();
            stitches.push(CompiledStitch::normal(
                r * a.cos(),
                r * a.sin(),
                Some(2),
                false,
            ));
        }
    }

    // Stop 3 (Pine Forest): Long jump (> 30 mm) to top-left stem (-28, +26) -> (-8, +14)
    stitches.push(CompiledStitch::color_change(-28.0, 26.0, 3));
    stitches.push(CompiledStitch::jump(-28.0, 26.0, Some(3)));
    for i in 0..14 {
        let t = i as f64 / 13.0;
        stitches.push(CompiledStitch::normal(
            -28.0 + t * 20.0,
            26.0 - t * 12.0,
            Some(3),
            false,
        ));
    }

    stitches.push(CompiledStitch::end(-8.0, 14.0));

    build_compiled_plan(
        "Atelier Rosette",
        stitches,
        palette,
        Some(HoopSpec::hoop_100x100()),
        FabricType::RawLinen,
    )
}

/// Deterministic xorshift64 PRNG for reproducible hostile fuzzing.
struct XorShift64(u64);

impl XorShift64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn fill_bytes(&mut self, len: usize) -> Vec<u8> {
        let mut v = Vec::with_capacity(len);
        for _ in 0..len {
            v.push((self.next() & 0xFF) as u8);
        }
        v
    }
}

#[test]
fn dst_balanced_ternary_exhaustive_roundtrip() {
    for flag in [0x03u8, 0x83u8, 0xC3u8] {
        for dx in -121..=121 {
            for dy in [
                -121, -81, -41, -40, -14, -13, -5, -4, -1, 0, 1, 4, 5, 13, 14, 40, 41, 81, 121,
            ] {
                let rec = encode_dst_record(dx, dy, flag);
                let (rx, ry, _kind) = decode_dst_record(rec);
                assert_eq!(
                    (rx, ry),
                    (dx, dy),
                    "DST ternary mismatch for dx={dx}, dy={dy}, flag={flag:#X}: rec={rec:02X?}"
                );
            }
        }
    }
}

#[test]
fn all_five_binary_formats_roundtrip_accurately() {
    let original = build_rich_test_plan();
    assert_eq!(original.color_stops.len(), 4);
    assert!(original.metrics.total_stitches > 200);

    let formats = [
        MachineFormat::Dst,
        MachineFormat::Pes,
        MachineFormat::Jef,
        MachineFormat::Exp,
        MachineFormat::Vp3,
    ];

    for fmt in formats {
        let encoded = encode_machine(fmt, &original)
            .unwrap_or_else(|e| panic!("encode {:?} failed: {e}", fmt));
        assert!(!encoded.is_empty(), "Encoded {:?} should not be empty", fmt);

        let decoded = decode_machine(fmt, &encoded)
            .unwrap_or_else(|e| panic!("decode {:?} failed: {e}", fmt));

        // 1. Exact normal stitch count preservation.
        assert_eq!(
            decoded.metrics.total_stitches, original.metrics.total_stitches,
            "{:?}: normal stitch count mismatch (got {}, expected {})",
            fmt, decoded.metrics.total_stitches, original.metrics.total_stitches
        );

        // 2. Exact color stop count preservation.
        assert_eq!(
            decoded.color_stops.len(),
            original.color_stops.len(),
            "{:?}: color stop count mismatch (got {}, expected {})",
            fmt,
            decoded.color_stops.len(),
            original.color_stops.len()
        );

        // 3. Bounding box coordinates within 0.3 mm (quantization is 0.1 mm).
        let ob = original.metrics.bounds;
        let db = decoded.metrics.bounds;
        assert!(
            (db.min_x - ob.min_x).abs() <= 0.3
                && (db.max_x - ob.max_x).abs() <= 0.3
                && (db.min_y - ob.min_y).abs() <= 0.3
                && (db.max_y - ob.max_y).abs() <= 0.3,
            "{:?}: bbox mismatch: decoded={db:?} vs original={ob:?}",
            fmt
        );
        assert!(
            (decoded.metrics.width_mm - original.metrics.width_mm).abs() <= 0.3
                && (decoded.metrics.height_mm - original.metrics.height_mm).abs() <= 0.3,
            "{:?}: width/height mismatch: ({:.2}x{:.2}) vs ({:.2}x{:.2})",
            fmt,
            decoded.metrics.width_mm,
            decoded.metrics.height_mm,
            original.metrics.width_mm,
            original.metrics.height_mm
        );
    }
}

#[test]
fn dst_header_and_long_jump_splitting_spec_compliance() {
    let plan = build_rich_test_plan();
    let bytes = encode_machine(MachineFormat::Dst, &plan).expect("encode dst");

    assert!(bytes.len() >= DST_HEADER_LEN + 3);
    let hdr = std::str::from_utf8(&bytes[..124]).expect("ASCII DST header");
    assert!(hdr.starts_with("LA:Atelier Rosette "), "hdr={hdr:?}");
    assert!(hdr.contains("ST:"));
    assert!(hdr.contains("CO:  3\r"), "hdr={hdr:?}");
    assert!(hdr.contains("+X:"));
    assert!(hdr.contains("-X:"));
    assert!(hdr.contains("+Y:"));
    assert!(hdr.contains("-Y:"));
    assert!(hdr.contains("PD:******\r"));
    assert_eq!(bytes[124], 0x1A);
    assert!(bytes[125..DST_HEADER_LEN].iter().all(|&b| b == b' '));
    assert_eq!(&bytes[bytes.len() - 3..], &[0x00, 0x00, 0xF3]);

    // Verify every single encoded record stays within ±121 tenths (±12.1 mm).
    let body = &bytes[DST_HEADER_LEN..];
    assert_eq!(body.len() % 3, 0);
    for rec in body.as_chunks::<3>().0 {
        let (dx, dy, _) = decode_dst_record(*rec);
        assert!(dx.abs() <= 121 && dy.abs() <= 121);
    }

    // Verify explicit 45 mm jump splits cleanly and lands accurately.
    let jump_plan = build_compiled_plan(
        "Long Jump Test",
        vec![
            CompiledStitch::normal(-22.5, -10.0, None, false),
            CompiledStitch::jump(22.5, 25.0, None),
            CompiledStitch::normal(22.5, 25.0, None, false),
            CompiledStitch::normal(25.0, 25.0, None, false),
            CompiledStitch::end(25.0, 25.0),
        ],
        ThreadColor::default_palette(),
        None,
        FabricType::RawLinen,
    );
    let dst = encode_machine(MachineFormat::Dst, &jump_plan).expect("encode jump dst");
    let dec = decode_machine(MachineFormat::Dst, &dst).expect("decode jump dst");
    assert_eq!(dec.metrics.total_stitches, 3);
    assert!((dec.metrics.bounds.min_x - (-22.5)).abs() <= 0.15);
    assert!((dec.metrics.bounds.max_x - 25.0).abs() <= 0.15);
    assert!((dec.metrics.bounds.max_y - 25.0).abs() <= 0.15);
}

#[test]
fn pes_v1_structure_thumbnails_and_raw_pec_decode() {
    let plan = build_rich_test_plan();
    let bytes = encode_machine(MachineFormat::Pes, &plan).expect("encode pes");

    assert_eq!(&bytes[0..8], b"#PES0001");
    let pec_offset = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    assert_eq!(pec_offset, 22);
    assert_eq!(&bytes[pec_offset..pec_offset + 3], b"LA:");
    assert_eq!(bytes[pec_offset + 34], 6); // 48px / 8
    assert_eq!(bytes[pec_offset + 35], 38); // 38 rows
    assert_eq!(bytes[pec_offset + 48], 3); // 4 colors - 1
    assert_eq!(
        &bytes[pec_offset + 517..pec_offset + 520],
        &[0x31, 0xFF, 0xF0]
    );

    // Verify 48×38 1-bit monochrome thumbnails exist after 0xFF and composite is non-blank!
    let expected_thumbs_bytes = (1 + 4) * 228;
    assert!(bytes.len() > pec_offset + 532 + expected_thumbs_bytes);
    let composite_thumb = &bytes[bytes.len() - expected_thumbs_bytes..bytes.len() - 4 * 228];
    assert!(
        composite_thumb.iter().any(|&b| b != 0),
        "PES composite 48x38 thumbnail should have rendered pixels"
    );

    // Raw #PEC0001 decode test: wrap the PEC section with #PEC0001 prefix.
    let mut raw_pec = b"#PEC0001".to_vec();
    raw_pec.extend_from_slice(&bytes[pec_offset..]);
    let decoded_pec = decode_machine(MachineFormat::Pes, &raw_pec).expect("decode raw PEC");
    assert_eq!(
        decoded_pec.metrics.total_stitches,
        plan.metrics.total_stitches
    );
    assert_eq!(decoded_pec.color_stops.len(), 4);

    // Synthetic #PES0060 v6 header test (falls back gracefully to PEC palette or extracts v6 colors).
    let mut pes_v6 = bytes.clone();
    pes_v6[4..8].copy_from_slice(b"0060");
    let decoded_v6 = decode_machine(MachineFormat::Pes, &pes_v6).expect("decode PES v6");
    assert_eq!(
        decoded_v6.metrics.total_stitches,
        plan.metrics.total_stitches
    );
    assert_eq!(decoded_v6.color_stops.len(), 4);
}

#[test]
fn jef_header_hoop_codes_and_janome_palette() {
    let plan = build_rich_test_plan();
    let bytes = encode_machine(MachineFormat::Jef, &plan).expect("encode jef");

    assert!(bytes.len() > JEF_FIXED_HEADER_LEN);
    let stitch_offset = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    let thread_count = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]) as usize;
    let hoop_code = u32::from_le_bytes([bytes[32], bytes[33], bytes[34], bytes[35]]);
    assert_eq!(thread_count, 4);
    assert_eq!(stitch_offset, JEF_FIXED_HEADER_LEN + 8 * thread_count);
    assert!(hoop_code <= 4);
    assert_eq!(&bytes[bytes.len() - 2..], &[0x80, 0x10]);

    let decoded = decode_machine(MachineFormat::Jef, &bytes).expect("decode jef");
    assert_eq!(decoded.color_stops.len(), 4);
    assert_eq!(decoded.metrics.total_stitches, plan.metrics.total_stitches);
    // Verify authentic Janome thread IDs resolved to real non-black colors for gold/crimson/forest.
    assert!(
        decoded.color_stops[1].thread.r > 150,
        "Gold should map to bright Janome thread"
    );
    assert!(
        decoded.color_stops[2].thread.r > 120,
        "Crimson should map to red Janome thread"
    );
}

#[test]
fn exp_opcodes_and_external_variant_compatibility() {
    let plan = build_rich_test_plan();
    let bytes = encode_machine(MachineFormat::Exp, &plan).expect("encode exp");
    assert_eq!(&bytes[bytes.len() - 2..], &[0x80, 0x80]);

    // External EXP stream using `0x80 0x02` normal marker and 2-byte `0x80 0x01` color change.
    let synthetic_exp: Vec<u8> = vec![
        0x80, 0x02, // explicit normal mode marker
        10, 0, // (1.0, 0.0)
        0, 10, // (1.0, 1.0)
        0x80, 0x01, // 2-byte color change (no 0x00 0x00)
        0x80, 0x04, 20, 0, // jump +2.0 mm X
        10, 0, // (4.0, 1.0)
        0x80, 0x80, // end
    ];
    let dec = decode_machine(MachineFormat::Exp, &synthetic_exp).expect("decode synthetic exp");
    assert_eq!(dec.metrics.total_stitches, 3);
    assert_eq!(dec.color_stops.len(), 2);
    assert!((dec.metrics.bounds.max_x - 4.0).abs() <= 0.15);
}

#[test]
fn vp3_exact_rgb_brand_catalog_and_hierarchy_roundtrip() {
    let plan = build_rich_test_plan();
    let bytes = encode_machine(MachineFormat::Vp3, &plan).expect("encode vp3");

    assert_eq!(&bytes[0..6], b"%vsm%\0");
    assert!(bytes.windows(3).any(|w| w == [0x00, 0x02, 0x00]));
    assert!(bytes.windows(3).any(|w| w == [0x00, 0x03, 0x00]));
    assert!(bytes.windows(3).any(|w| w == [0x00, 0x05, 0x00]));
    assert!(bytes.windows(3).any(|w| w == [0x00, 0x01, 0x00]));

    let decoded = decode_machine(MachineFormat::Vp3, &bytes).expect("decode vp3");
    assert_eq!(decoded.title, "Atelier Rosette");
    assert_eq!(decoded.color_stops.len(), 4);
    assert_eq!(decoded.metrics.total_stitches, plan.metrics.total_stitches);

    // VP3 preserves exact 24-bit RGB, catalog code, and thread name!
    for (dec_stop, orig_stop) in decoded.color_stops.iter().zip(plan.color_stops.iter()) {
        assert_eq!(
            (dec_stop.thread.r, dec_stop.thread.g, dec_stop.thread.b),
            (orig_stop.thread.r, orig_stop.thread.g, orig_stop.thread.b),
            "VP3 must preserve exact RGB for {}",
            orig_stop.thread.name
        );
        assert_eq!(dec_stop.thread.code, orig_stop.thread.code);
        assert_eq!(dec_stop.thread.name, orig_stop.thread.name);
        assert_eq!(dec_stop.thread.brand, orig_stop.thread.brand);
    }
}

#[test]
fn hostile_corrupted_truncated_and_random_inputs_never_panic() {
    let plan = build_rich_test_plan();
    let formats = [
        MachineFormat::Dst,
        MachineFormat::Pes,
        MachineFormat::Jef,
        MachineFormat::Exp,
        MachineFormat::Vp3,
    ];

    // 1. Empty and single-byte inputs.
    for fmt in formats {
        assert!(decode_machine(fmt, &[]).is_err());
        let _ = decode_machine(fmt, &[0x80]);
        let _ = decode_machine(fmt, &[0xFF; 16]);
    }

    // 2. Truncate valid files at every step across header & stitch stream.
    for fmt in formats {
        let valid = encode_machine(fmt, &plan).expect("encode valid");
        let step = (valid.len() / 64).max(1);
        for cut in (0..valid.len()).step_by(step) {
            let _ = decode_machine(fmt, &valid[..cut]);
        }
        // Corrupt header bytes with 0xFF and 0x00.
        let mut ff_hdr = valid.clone();
        for b in ff_hdr.iter_mut().take(64) {
            *b = 0xFF;
        }
        let _ = decode_machine(fmt, &ff_hdr);

        // Corrupt middle payload with valid magic intact.
        let mut mid_corrupt = valid.clone();
        let start = 16.min(mid_corrupt.len());
        let end = (start + 128).min(mid_corrupt.len());
        for b in &mut mid_corrupt[start..end] {
            *b ^= 0xA5;
        }
        let _ = decode_machine(fmt, &mid_corrupt);
    }

    // 3. Random PRNG bytes + valid-magic-with-hostile-lengths across all 5 decoders.
    let mut rng = XorShift64(0xDEAD_BEEF_CAFE_1234);
    for i in 0..80 {
        let len = (rng.next() as usize % 1500) + 1;
        let mut buf = rng.fill_bytes(len);
        for fmt in formats {
            let _ = decode_machine(fmt, &buf);
        }
        // Stamp valid headers with random payloads.
        if buf.len() >= 600 {
            buf[0..8].copy_from_slice(b"#PES0001");
            let _ = decode_machine(MachineFormat::Pes, &buf);
            buf[0..8].copy_from_slice(b"#PES0060");
            let _ = decode_machine(MachineFormat::Pes, &buf);
            buf[0..6].copy_from_slice(b"%vsm%\0");
            let _ = decode_machine(MachineFormat::Vp3, &buf);
            if i % 2 == 0 {
                // Overflowing JEF offset / thread counts
                buf[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
                buf[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
                let _ = decode_machine(MachineFormat::Jef, &buf);
            }
        }
    }

    // 4. Hostile & malformed SVG inputs must never panic.
    let hostile_svgs = [
        "",
        "   ",
        "not xml at all",
        "<svg><path d=\"M NaN Inf L 1e999 -1e999 A 0 0 0 11 5 5 Z\"/></svg>",
        "<svg><g transform=\"rotate(999999) scale(0) matrix(1,2,3)\"><rect width=\"-5\" height=\"0\"/></g></svg>",
        "<svg><!-- unclosed comment",
        "<svg><path d=\"ZZZZZZZZ M 0 0 C 1 2 3\"/></svg>",
        &"<g>".repeat(500),
    ];
    for bad in hostile_svgs {
        let _ = import_svg_paths(bad, 80.0);
    }
}

#[test]
fn svg_export_and_import_full_geometry_and_transforms() {
    // 1. Export SVG from compiled plan and verify structure + XML escaping.
    let mut plan = build_rich_test_plan();
    plan.title = "Badge <A & B> \"Test\"".into();
    let svg_out = export_svg(&plan);
    assert!(svg_out.contains("xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg_out.contains("Badge &lt;A &amp; B&gt; &quot;Test&quot;"));
    assert!(svg_out.contains("id=\"stop-1\""));
    assert!(svg_out.contains("id=\"stop-4\""));
    assert!(svg_out.contains("id=\"fabric-weave\""));
    assert!(svg_out.contains("id=\"hoop-guide\""));

    // 2. Import complex SVG with every primitive, transforms, compound hole, fill & stroke.
    let sample_svg = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100">
  <defs><rect x="0" y="0" width="999" height="999" fill="red"/></defs>
  <g transform="translate(10, 5)">
    <!-- Compound donut path (outer + hole) with curves & arc -->
    <path id="donut" fill="#1B2A4A" stroke="none"
          d="M 20 10 H 80 A 20 20 0 0 1 100 30 V 70 C 100 85 85 90 70 90 H 20 Z
             M 40 30 H 70 V 60 H 40 Z"/>
    <!-- Rounded rect with thick gold stroke -> SatinBorder -->
    <rect id="frame" x="110" y="10" width="70" height="70" rx="8" ry="8"
          fill="none" stroke="#D49B42" stroke-width="5"/>
    <!-- Circle + Ellipse + Polygon + Polyline + Line -->
    <circle cx="145" cy="45" r="16" style="fill: crimson; stroke: none;"/>
    <ellipse cx="50" cy="50" rx="8" ry="5" fill="rgb(46, 111, 78)"/>
    <polygon points="10,10 25,5 20,25" fill="gold" transform="rotate(15, 18, 15)"/>
    <polyline points="110,85 130,90 150,85 170,90" fill="none" stroke="navy" stroke-width="1.2"/>
    <line x1="10" y1="88" x2="90" y2="88" stroke="#2E6F4E" stroke-width="1"/>
  </g>
</svg>"##;

    let doc = import_svg_paths(sample_svg, 90.0).expect("import complex SVG");
    assert!(
        doc.objects.len() >= 6,
        "Expected >=6 imported objects, got {}",
        doc.objects.len()
    );
    assert!(doc.palette.len() >= 4, "Expected distinct thread colors");

    // Verify bounding width normalized to ~90 mm and centered near (0, 0).
    let mut bounds = tambour_model::BBox::empty();
    for obj in &doc.objects {
        bounds = bounds.union(obj.geometry.approx_bounds());
    }
    assert!(
        (bounds.width() - 90.0).abs() <= 4.0,
        "Imported width should scale to ~90 mm, got {:.2}",
        bounds.width()
    );
    assert!(
        bounds.center().x.abs() <= 2.0 && bounds.center().y.abs() <= 2.0,
        "Imported geometry should be centered near (0,0), got {:?}",
        bounds.center()
    );

    // Verify compound donut produced a Fill with a hole!
    let has_fill_with_hole = doc.objects.iter().any(|o| {
        matches!(
            &o.geometry,
            ObjectGeometry::Fill { holes, .. } if !holes.is_empty()
        )
    });
    assert!(
        has_fill_with_hole,
        "Compound SVG path should detect inner hole"
    );

    // Verify thick stroke became SatinBorder and thin stroke became Single/TripleBean.
    let has_satin_border = doc.objects.iter().any(|o| {
        matches!(
            &o.geometry,
            ObjectGeometry::Run {
                style: RunStyle::SatinBorder,
                ..
            }
        )
    });
    assert!(
        has_satin_border,
        "Thick SVG stroke should map to RunStyle::SatinBorder"
    );

    let has_run = doc.objects.iter().any(|o| {
        matches!(
            &o.geometry,
            ObjectGeometry::Run {
                style: RunStyle::Single | RunStyle::TripleBean,
                ..
            }
        )
    });
    assert!(
        has_run,
        "Thin SVG stroke should map to Single/TripleBean Run"
    );
}

#[test]
fn render_preview_png_produces_rich_photorealistic_output() {
    let plan = build_rich_test_plan();
    let png_bytes = render_preview_png(&plan, 640, 640).expect("render png");
    assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    let decoder = png::Decoder::new(png_bytes.as_slice());
    let mut reader = decoder.read_info().expect("decode png header");
    let mut img_buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut img_buf).expect("decode png pixels");
    assert_eq!(info.width, 640);
    assert_eq!(info.height, 640);
    assert_eq!(info.color_type, png::ColorType::Rgb);

    let pixels = &img_buf[..info.buffer_size()];
    let mut crimson_px = 0usize;
    let mut gold_px = 0usize;
    let mut navy_px = 0usize;
    let mut forest_px = 0usize;
    let mut fabric_px = 0usize;

    for rgb in pixels.as_chunks::<3>().0 {
        let [r, g, b] = *rgb;
        if r > 125 && g < 75 && b < 65 {
            crimson_px += 1;
        }
        if r > 170 && g > 115 && b < 95 && r > g.saturating_add(25) {
            gold_px += 1;
        }
        if b > r.saturating_add(15) && b > 50 && r < 60 {
            navy_px += 1;
        }
        if g > r.saturating_add(20) && g > b.saturating_add(15) && g > 70 {
            forest_px += 1;
        }
        if r > 205 && g > 195 && b > 175 {
            fabric_px += 1;
        }
    }

    assert!(
        fabric_px > 50_000,
        "Expected woven linen fabric pixels, got {fabric_px}"
    );
    assert!(
        crimson_px > 100,
        "Expected crimson thread pixels, got {crimson_px}"
    );
    assert!(gold_px > 100, "Expected gold thread pixels, got {gold_px}");
    assert!(navy_px > 100, "Expected navy thread pixels, got {navy_px}");
    assert!(
        forest_px > 40,
        "Expected forest thread pixels, got {forest_px}"
    );

    // Exercise all 8 fabric presets & all 4 hoop shapes cleanly.
    let shapes = [
        HoopShape::RoundedRect,
        HoopShape::Rectangle,
        HoopShape::Round,
        HoopShape::Oval,
    ];
    for (i, preset) in FabricType::all_presets().into_iter().enumerate() {
        let mut p = plan.clone();
        p.fabric = preset.fabric;
        p.hoop.shape = shapes[i % shapes.len()];
        let out = render_preview_png(&p, 160, 160).expect("render fabric/hoop variant");
        assert!(out.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}

#[test]
fn render_operator_pdf_is_valid_pdf_1_4_with_exact_xref_and_image_xobject() {
    let plan = build_rich_test_plan();
    let pdf = render_operator_pdf(&plan).expect("render pdf");

    assert!(pdf.starts_with(b"%PDF-1.4\n"));
    let pdf_latin1: String = pdf.iter().map(|&b| b as char).collect();

    assert!(pdf_latin1.contains("/Type /Catalog"));
    assert!(pdf_latin1.contains("/Type /Pages"));
    assert!(pdf_latin1.contains("/BaseFont /Helvetica-Bold"));
    assert!(pdf_latin1.contains("/BaseFont /Courier"));
    assert!(pdf_latin1.contains("/Subtype /Image"));
    assert!(pdf_latin1.contains("/Filter /FlateDecode"));
    assert!(pdf_latin1.contains("/Predictor 15"));
    assert!(pdf_latin1.contains("TAMBOUR PRODUCTION RUN SHEET"));
    assert!(pdf_latin1.contains("Atelier Rosette"));
    assert!(pdf_latin1.contains("Midnight Navy"));
    assert!(pdf_latin1.contains("Raw Brass Gold"));
    assert!(pdf_latin1.contains("Atelier Crimson"));
    assert!(pdf_latin1.contains("Pine Forest"));
    assert!(pdf_latin1.contains("ALGD LTD"));
    assert!(pdf_latin1.contains("trailer"));
    assert!(pdf_latin1.ends_with("%%EOF\n"));

    // Verify exact byte-offset xref integrity for every single indirect object!
    let startxref_marker = b"startxref\n";
    let startxref_pos = pdf
        .windows(startxref_marker.len())
        .rposition(|w| w == startxref_marker)
        .expect("missing startxref");
    let after_startxref = std::str::from_utf8(&pdf[startxref_pos + startxref_marker.len()..])
        .expect("ASCII startxref tail");
    let xref_offset: usize = after_startxref
        .lines()
        .next()
        .expect("missing xref offset line")
        .trim()
        .parse()
        .expect("invalid xref offset integer");
    assert_eq!(&pdf[xref_offset..xref_offset + 5], b"xref\n");

    let xref_section =
        std::str::from_utf8(&pdf[xref_offset..startxref_pos]).expect("ASCII xref table");
    let mut lines = xref_section.lines();
    assert_eq!(lines.next(), Some("xref"));
    let count_line = lines.next().expect("xref header line");
    let obj_count: usize = count_line
        .split_whitespace()
        .nth(1)
        .expect("xref obj count")
        .parse()
        .expect("valid obj count");
    assert!(obj_count >= 10);

    // Entry 0 is free object 0000000000 65535 f
    let free_entry = lines.next().expect("free entry");
    assert!(free_entry.starts_with("0000000000 65535 f"));

    // Every object 1..obj_count must start at the exact recorded byte offset!
    for id in 1..obj_count {
        let entry = lines.next().expect("xref object entry");
        let off: usize = entry[0..10].parse().expect("10-digit xref offset");
        let expected_hdr = format!("{id} 0 obj\n");
        assert_eq!(
            &pdf[off..off + expected_hdr.len()],
            expected_hdr.as_bytes(),
            "xref offset mismatch for object {id} at byte {off}"
        );
    }

    // Verify multi-page overflow (>14 stops) + warning diagnostics branch!
    let mut many_stops = plan.clone();
    many_stops.color_stops = (0..16)
        .map(|i| {
            let mut s = plan.color_stops[i % plan.color_stops.len()].clone();
            s.stop_index = i;
            s.thread.name = format!("Thread Stop {:02}", i + 1);
            s
        })
        .collect();
    many_stops.warnings.push(DiagnosticWarning {
        code: "HIGH_DENSITY".into(),
        severity: WarningSeverity::Danger,
        message: "8.4 penetrations/mm2 near corner".into(),
        location: Some(Point::new(5.0, 5.0)),
        object_id: None,
    });
    let pdf_multi = render_operator_pdf(&many_stops).expect("render multipage pdf");
    let multi_str: String = pdf_multi.iter().map(|&b| b as char).collect();
    assert!(multi_str.contains("/Count 2"));
    assert!(multi_str.contains("Thread Stop 16"));
    assert!(multi_str.contains("DENSITY & SAFETY DIAGNOSTICS"));
}

#[test]
fn default_format_codec_and_plan_to_document_work() {
    let codec = DefaultFormatCodec;
    let plan = build_rich_test_plan();

    let dst = codec
        .encode_machine(MachineFormat::Dst, &plan)
        .expect("codec dst");
    let dec = codec
        .decode_machine(MachineFormat::Dst, &dst)
        .expect("codec decode dst");
    assert_eq!(dec.metrics.total_stitches, plan.metrics.total_stitches);

    let png = codec
        .render_preview_png(&plan, 128, 128)
        .expect("codec png");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));

    let pdf = codec.render_operator_pdf(&plan).expect("codec pdf");
    assert!(pdf.starts_with(b"%PDF-1.4\n"));

    let tmb_bytes = encode_machine(MachineFormat::Tmb, &plan).expect("encode tmb");
    let doc_roundtrip = tambour_model::TambourDocument::from_json(
        std::str::from_utf8(&tmb_bytes).expect("utf8 tmb"),
    )
    .expect("valid tmb json");
    assert!(!doc_roundtrip.objects.is_empty());

    let doc = plan_to_document(&plan);
    assert_eq!(doc.palette.len(), 4);
    assert!(doc.objects.len() >= 4);
}

/// Build a dense ~6,500-stitch botanical medallion with real 0.42 mm tatami fills,
/// radial satin petal columns, curved satin wreath ring, and underlay passes — ideal for
/// visual verification of 3D thread rendering, anisotropic sheen, and PDF operator sheets.
fn build_dense_medallion_plan(fabric: FabricType, hoop: HoopSpec) -> CompiledPlan {
    let palette = vec![
        ThreadColor::new(
            "t_navy",
            ThreadBrand::MadeiraRayon40,
            "1043",
            "Midnight Navy",
            27,
            42,
            74,
        ),
        ThreadColor::new(
            "t_gold",
            ThreadBrand::MadeiraRayon40,
            "1070",
            "Raw Brass Gold",
            212,
            155,
            66,
        ),
        ThreadColor::new(
            "t_crimson",
            ThreadBrand::MadeiraRayon40,
            "1147",
            "Atelier Crimson",
            176,
            50,
            39,
        ),
        ThreadColor::new(
            "t_forest",
            ThreadBrand::MadeiraRayon40,
            "1370",
            "Pine Forest",
            46,
            111,
            78,
        ),
        ThreadColor::new(
            "t_ivory",
            ThreadBrand::MadeiraRayon40,
            "1002",
            "Warm Ivory",
            243,
            238,
            224,
        ),
    ];

    let mut stitches = Vec::with_capacity(8000);

    // 1. Midnight Navy: Dense tatami circular background shield (radius 34 mm, 0.48 mm row spacing, 3.4 mm stitch len)
    let shield_r = 34.0f64;
    // Perpendicular underlay first
    let mut ux = -shield_r + 2.0;
    let mut up = true;
    while ux <= shield_r - 2.0 {
        let half_y = (shield_r * shield_r - ux * ux).max(0.0).sqrt();
        if half_y > 1.0 {
            let (y0, y1) = if up {
                (-half_y, half_y)
            } else {
                (half_y, -half_y)
            };
            let steps = ((y1 - y0).abs() / 4.2).ceil().max(1.0) as usize;
            for i in 0..=steps {
                let t = i as f64 / steps as f64;
                stitches.push(CompiledStitch::normal(
                    ux,
                    y0 + (y1 - y0) * t,
                    Some(0),
                    true,
                ));
            }
            up = !up;
        }
        ux += 2.2;
    }
    // Top tatami rows at 22° angle
    let ang = 22.0f64.to_radians();
    let (sa, ca) = ang.sin_cos();
    let mut row_i = 0usize;
    let mut ry = -shield_r;
    while ry <= shield_r {
        let half_x = (shield_r * shield_r - ry * ry).max(0.0).sqrt();
        if half_x > 0.6 {
            let (x0, x1) = if row_i.is_multiple_of(2) {
                (-half_x, half_x)
            } else {
                (half_x, -half_x)
            };
            let span = (x1 - x0).abs();
            let stagger = (row_i % 3) as f64 * 1.1;
            let step_mm = 3.4;
            let mut d = 0.0;
            while d <= span {
                let s = if x1 >= x0 { x0 + d } else { x0 - d };
                let wx = s * ca - ry * sa;
                let wy = s * sa + ry * ca;
                stitches.push(CompiledStitch::normal(wx, wy, Some(0), false));
                let next_step = if d == 0.0 && stagger > 0.1 {
                    stagger
                } else {
                    step_mm
                };
                d += next_step;
            }
            let wx = x1 * ca - ry * sa;
            let wy = x1 * sa + ry * ca;
            stitches.push(CompiledStitch::normal(wx, wy, Some(0), false));
            row_i += 1;
        }
        ry += 0.48;
    }

    // 2. Raw Brass Gold: Wide glossy satin border ring (inner r = 32.0, outer r = 36.8 mm, 0.40 mm pitch)
    stitches.push(CompiledStitch::trim(0.0, 0.0, Some(0)));
    stitches.push(CompiledStitch::color_change(34.0, 0.0, 1));
    stitches.push(CompiledStitch::jump(32.0, 0.0, Some(1)));
    let ring_stitches = 540usize;
    for i in 0..=ring_stitches {
        let a = (i as f64 / ring_stitches as f64) * std::f64::consts::TAU;
        let r = if i.is_multiple_of(2) { 32.0 } else { 36.8 };
        stitches.push(CompiledStitch::normal(
            r * a.cos(),
            r * a.sin(),
            Some(1),
            false,
        ));
    }

    // 3. Pine Forest: 8 botanical laurel leaves arranged around inner ring (radial satin columns!)
    stitches.push(CompiledStitch::trim(34.0, 0.0, Some(1)));
    stitches.push(CompiledStitch::color_change(0.0, 0.0, 3));
    for leaf in 0..8 {
        let base_ang = leaf as f64 * (std::f64::consts::TAU / 8.0) + 0.39;
        let (sl, cl) = base_ang.sin_cos();
        let leaf_len = 25.0;
        let n = 72usize;
        let start_x = 6.0 * cl;
        let start_y = 6.0 * sl;
        if leaf > 0 {
            stitches.push(CompiledStitch::trim(start_x, start_y, Some(3)));
        }
        stitches.push(CompiledStitch::jump(start_x, start_y, Some(3)));
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let along = 6.0 + t * leaf_len;
            let half_w = 5.2 * (t * std::f64::consts::PI).sin().powf(0.72);
            let side = if i.is_multiple_of(2) { half_w } else { -half_w };
            let px = along * cl - side * sl;
            let py = along * sl + side * cl;
            stitches.push(CompiledStitch::normal(px, py, Some(3), false));
        }
    }

    // 4. Atelier Crimson: 6-petal curved satin Tudor rosette in center
    stitches.push(CompiledStitch::trim(0.0, 0.0, Some(3)));
    stitches.push(CompiledStitch::color_change(0.0, 0.0, 2));
    for petal in 0..6 {
        let base_ang = petal as f64 * (std::f64::consts::TAU / 6.0);
        let (sp, cp) = base_ang.sin_cos();
        let start_x = 3.5 * cp;
        let start_y = 3.5 * sp;
        if petal > 0 {
            stitches.push(CompiledStitch::trim(start_x, start_y, Some(2)));
        }
        stitches.push(CompiledStitch::jump(start_x, start_y, Some(2)));
        let n = 64usize;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let along = 3.5 + t * 17.5;
            let half_w = 5.6 * (t * std::f64::consts::PI).sin().powf(0.65);
            let side = if i.is_multiple_of(2) { half_w } else { -half_w };
            let px = along * cp - side * sp;
            let py = along * sp + side * cp;
            stitches.push(CompiledStitch::normal(px, py, Some(2), false));
        }
    }

    // 5. Warm Ivory: Satin center boss circle + crisp decorative running stitches
    stitches.push(CompiledStitch::trim(0.0, 0.0, Some(2)));
    stitches.push(CompiledStitch::color_change(0.0, 0.0, 4));
    stitches.push(CompiledStitch::jump(-5.0, 0.0, Some(4)));
    let boss_n = 56usize;
    for i in 0..=boss_n {
        let t = i as f64 / boss_n as f64;
        let x = -5.0 + t * 10.0;
        let half_y = (25.0 - x * x).max(0.0).sqrt();
        let y = if i.is_multiple_of(2) { half_y } else { -half_y };
        stitches.push(CompiledStitch::normal(x, y, Some(4), false));
    }

    stitches.push(CompiledStitch::end(5.0, 0.0));

    build_compiled_plan(
        "Tudor Botanical Medallion",
        stitches,
        palette,
        Some(hoop),
        fabric,
    )
}

#[test]
fn dense_medallion_render_performance_and_optional_visual_dump() {
    let plan_linen = build_dense_medallion_plan(FabricType::RawLinen, HoopSpec::hoop_100x100());
    assert!(
        plan_linen.metrics.total_stitches >= 3_500,
        "Expected dense medallion >= 3500 stitches, got {}",
        plan_linen.metrics.total_stitches
    );

    // Round-trip the dense medallion across all 5 binary formats too!
    for fmt in [
        MachineFormat::Dst,
        MachineFormat::Pes,
        MachineFormat::Jef,
        MachineFormat::Exp,
        MachineFormat::Vp3,
    ] {
        let encoded = encode_machine(fmt, &plan_linen).expect("encode dense medallion");
        let decoded = decode_machine(fmt, &encoded).expect("decode dense medallion");
        assert_eq!(
            decoded.metrics.total_stitches, plan_linen.metrics.total_stitches,
            "Dense medallion stitch count mismatch for {fmt:?}"
        );
        assert_eq!(
            decoded.color_stops.len(),
            5,
            "Dense medallion color stops mismatch for {fmt:?}"
        );
    }

    let t0 = std::time::Instant::now();
    let png_linen = render_preview_png(&plan_linen, 800, 800).expect("render 800x800 linen png");
    let elapsed_ms = t0.elapsed().as_millis();
    assert!(png_linen.starts_with(b"\x89PNG\r\n\x1a\n"));

    let pdf_bytes = render_operator_pdf(&plan_linen).expect("render medallion pdf");
    assert!(pdf_bytes.starts_with(b"%PDF-1.4\n"));

    if let Ok(dump_dir) = std::env::var("TAMBOUR_VISUAL_DUMP_DIR") {
        let dir = std::path::Path::new(&dump_dir);
        std::fs::create_dir_all(dir).expect("create visual dump dir");
        std::fs::write(dir.join("medallion_linen_800.png"), &png_linen).expect("write linen png");
        std::fs::write(dir.join("medallion_runsheet.pdf"), &pdf_bytes).expect("write pdf");
        let svg = export_svg(&plan_linen);
        std::fs::write(dir.join("medallion.svg"), svg.as_bytes()).expect("write svg");

        let plan_denim =
            build_dense_medallion_plan(FabricType::IndigoDenim, HoopSpec::hoop_150_round());
        let png_denim =
            render_preview_png(&plan_denim, 800, 800).expect("render 800x800 denim round png");
        std::fs::write(dir.join("medallion_denim_round_800.png"), &png_denim)
            .expect("write denim png");
        eprintln!(
            "Visual dump written to {dump_dir} ({} stitches, 800x800 PNG rendered in {elapsed_ms} ms, PDF {} bytes)",
            plan_linen.metrics.total_stitches,
            pdf_bytes.len()
        );
    }
}

#[test]
fn jef_selects_all_five_janome_hoop_codes() {
    let cases = [
        (30.0, 30.0, 1u32),   // Hoop C (50x50)
        (110.0, 70.0, 3u32),  // Hoop F (126x90)
        (110.0, 100.0, 0u32), // Hoop A (126x110)
        (130.0, 180.0, 2u32), // Hoop B (140x200)
        (180.0, 180.0, 4u32), // Hoop D (200x200)
    ];
    for (w, h, expected_code) in cases {
        let hw = w * 0.5;
        let hh = h * 0.5;
        let p = build_compiled_plan(
            "Hoop Size",
            vec![
                CompiledStitch::normal(-hw, -hh, None, false),
                CompiledStitch::normal(hw, -hh, None, false),
                CompiledStitch::normal(hw, hh, None, false),
                CompiledStitch::normal(-hw, hh, None, false),
                CompiledStitch::end(-hw, hh),
            ],
            ThreadColor::default_palette(),
            None,
            FabricType::RawLinen,
        );
        let bytes = encode_machine(MachineFormat::Jef, &p).expect("encode jef hoop");
        let code = u32::from_le_bytes([bytes[32], bytes[33], bytes[34], bytes[35]]);
        assert_eq!(code, expected_code, "Wrong JEF hoop code for {w}x{h} mm");
    }
}
