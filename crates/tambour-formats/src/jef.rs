//! Janome `.JEF` industrial binary embroidery codec (full read & write).
//!
//! Specification implemented:
//! - Exact 116-byte binary header: stitch offset, flags, 14-byte ASCII timestamp,
//!   thread count, point count, real Janome hoop code (`0=A, 1=C, 2=B, 3=F, 4=D`),
//!   design extents from center, and margin blocks for all 4 Janome hoop slots.
//! - Authentic 78-color Janome thread color ID table + thread type table (`0x0D`).
//! - JEF stitch stream (`0x80 0x01` color change, `0x80 0x02 dx dy` jump/trim,
//!   `0x80 0x10` end, signed `i8` `(dx, dy)` normal stitch with auto-splitting >12.7 mm).

use tambour_model::{
    CompiledPlan, CompiledStitch, FabricType, HoopShape, HoopSpec, StitchOp, TambourResult,
    ThreadColor,
};

use crate::common::{
    ByteReader, MAX_COLOR_STOPS, MAX_DECODED_STITCHES, build_compiled_plan, format_err,
    mm_to_tenths, split_delta, split_plan_into_color_blocks, tenths_to_mm,
};
use crate::palettes::{janome_jef_thread, thread_to_janome_jef_id};

/// Fixed JEF header size prior to the thread color ID table.
pub const JEF_FIXED_HEADER_LEN: usize = 116;

/// Maximum signed single-step delta in 0.1 mm (`127`, avoiding `0x80 = -128` escape byte!).
const JEF_MAX_DELTA: i32 = 127;

/// Deterministic ASCII timestamp (`YYYYMMDDHHMMSS`, WASM-safe).
const JEF_TIMESTAMP: &[u8; 14] = b"20261224000000";

/// Choose the authentic Janome hoop code for design dimensions (in mm).
/// - `1` = Hoop C (50 × 50 mm)
/// - `3` = Hoop F (126 × 90 mm)
/// - `0` = Hoop A (126 × 110 mm)
/// - `2` = Hoop B (140 × 200 mm)
/// - `4` = Hoop D (200 × 200 mm)
fn select_janome_hoop_code(width_mm: f64, height_mm: f64) -> u32 {
    if width_mm <= 50.0 && height_mm <= 50.0 {
        1 // C: 50x50
    } else if width_mm <= 126.0 && height_mm <= 90.0 {
        3 // F: 126x90
    } else if width_mm <= 126.0 && height_mm <= 110.0 {
        0 // A: 126x110
    } else if width_mm <= 140.0 && height_mm <= 200.0 {
        2 // B: 140x200
    } else {
        4 // D: 200x200
    }
}

/// Map a Janome hoop code (`0..=4`) to a `HoopSpec`.
fn janome_hoop_spec(code: u32) -> HoopSpec {
    match code {
        0 => HoopSpec {
            id: "janome_a".into(),
            name: "126 × 110 mm (Janome Hoop A)".into(),
            brand: "Janome".into(),
            width_mm: 126.0,
            height_mm: 110.0,
            corner_radius_mm: 14.0,
            shape: HoopShape::RoundedRect,
        },
        1 => HoopSpec {
            id: "janome_c".into(),
            name: "50 × 50 mm (Janome Hoop C)".into(),
            brand: "Janome".into(),
            width_mm: 50.0,
            height_mm: 50.0,
            corner_radius_mm: 8.0,
            shape: HoopShape::RoundedRect,
        },
        2 => HoopSpec {
            id: "janome_b".into(),
            name: "140 × 200 mm (Janome Hoop B)".into(),
            brand: "Janome".into(),
            width_mm: 140.0,
            height_mm: 200.0,
            corner_radius_mm: 16.0,
            shape: HoopShape::RoundedRect,
        },
        3 => HoopSpec {
            id: "janome_f".into(),
            name: "126 × 90 mm (Janome Hoop F)".into(),
            brand: "Janome".into(),
            width_mm: 126.0,
            height_mm: 90.0,
            corner_radius_mm: 12.0,
            shape: HoopShape::RoundedRect,
        },
        _ => HoopSpec::hoop_200x200(),
    }
}

/// Write a 4 × `i32 LE` hoop-margin block (`left, top, right, bottom` clearance from design to hoop border,
/// or all `-1` if the design does not fit inside the hoop).
fn write_hoop_margin_block(
    out: &mut Vec<u8>,
    half_w_tenths: i32,
    half_h_tenths: i32,
    ext_left: i32,
    ext_top: i32,
    ext_right: i32,
    ext_bottom: i32,
) {
    let fits = ext_left <= half_w_tenths
        && ext_right <= half_w_tenths
        && ext_top <= half_h_tenths
        && ext_bottom <= half_h_tenths;
    let vals = if fits {
        [
            half_w_tenths - ext_left,
            half_h_tenths - ext_top,
            half_w_tenths - ext_right,
            half_h_tenths - ext_bottom,
        ]
    } else {
        [-1, -1, -1, -1]
    };
    for v in vals {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// Encode a `CompiledPlan` into a spec-compliant Janome `.JEF` binary buffer.
pub fn encode_jef(plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
    let blocks = split_plan_into_color_blocks(plan);

    let mut thread_ids: Vec<u32> = if blocks.is_empty() {
        vec![1] // Janome Black
    } else {
        blocks
            .iter()
            .take(MAX_COLOR_STOPS)
            .map(|b| thread_to_janome_jef_id(&b.thread))
            .collect()
    };
    if thread_ids.is_empty() {
        thread_ids.push(1);
    }

    // Build JEF stitch stream (Y-up, 0.1 mm).
    let mut stitch_bytes: Vec<u8> = Vec::with_capacity(plan.stitches.len() * 2 + 32);
    let mut cur_x: i32 = 0;
    let mut cur_y: i32 = 0;
    let mut min_x: i32 = 0;
    let mut max_x: i32 = 0;
    let mut min_y: i32 = 0;
    let mut max_y: i32 = 0;
    let mut has_bounds = false;
    let mut has_stitched = false;

    let mut update_bounds = |x: i32, y: i32| {
        if !has_bounds {
            min_x = x;
            max_x = x;
            min_y = y;
            max_y = y;
            has_bounds = true;
        } else {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    };

    for (block_idx, block) in blocks.iter().take(MAX_COLOR_STOPS).enumerate() {
        if block_idx > 0 {
            // Canonical 4-byte Janome JEF color change.
            stitch_bytes.extend_from_slice(&[0x80, 0x01, 0x00, 0x00]);
        }

        for st in &block.stitches {
            let tx = mm_to_tenths(st.x);
            let ty = mm_to_tenths(st.y);

            match st.op {
                StitchOp::Normal => {
                    let dx = tx - cur_x;
                    let dy = ty - cur_y;
                    if !has_stitched {
                        if dx != 0 || dy != 0 {
                            for (sx, sy) in split_delta(dx, dy, JEF_MAX_DELTA) {
                                stitch_bytes.extend_from_slice(&[
                                    0x80,
                                    0x02,
                                    (sx as i8) as u8,
                                    (sy as i8) as u8,
                                ]);
                                cur_x += sx;
                                cur_y += sy;
                            }
                        }
                        stitch_bytes.extend_from_slice(&[0x00, 0x00]);
                        update_bounds(cur_x, cur_y);
                        has_stitched = true;
                    } else if dx.abs() <= JEF_MAX_DELTA && dy.abs() <= JEF_MAX_DELTA {
                        stitch_bytes.push((dx as i8) as u8);
                        stitch_bytes.push((dy as i8) as u8);
                        cur_x += dx;
                        cur_y += dy;
                        update_bounds(cur_x, cur_y);
                    } else {
                        let steps = split_delta(dx, dy, JEF_MAX_DELTA);
                        let last = steps.len().saturating_sub(1);
                        for (i, (sx, sy)) in steps.into_iter().enumerate() {
                            if i == last {
                                stitch_bytes.push((sx as i8) as u8);
                                stitch_bytes.push((sy as i8) as u8);
                            } else {
                                stitch_bytes.extend_from_slice(&[
                                    0x80,
                                    0x02,
                                    (sx as i8) as u8,
                                    (sy as i8) as u8,
                                ]);
                            }
                            cur_x += sx;
                            cur_y += sy;
                        }
                        update_bounds(cur_x, cur_y);
                    }
                }
                StitchOp::Jump => {
                    let dx = tx - cur_x;
                    let dy = ty - cur_y;
                    if dx != 0 || dy != 0 {
                        for (sx, sy) in split_delta(dx, dy, JEF_MAX_DELTA) {
                            stitch_bytes.extend_from_slice(&[
                                0x80,
                                0x02,
                                (sx as i8) as u8,
                                (sy as i8) as u8,
                            ]);
                            cur_x += sx;
                            cur_y += sy;
                        }
                    }
                }
                StitchOp::Trim => {
                    let dx = tx - cur_x;
                    let dy = ty - cur_y;
                    if dx != 0 || dy != 0 {
                        for (sx, sy) in split_delta(dx, dy, JEF_MAX_DELTA) {
                            stitch_bytes.extend_from_slice(&[
                                0x80,
                                0x02,
                                (sx as i8) as u8,
                                (sy as i8) as u8,
                            ]);
                            cur_x += sx;
                            cur_y += sy;
                        }
                    }
                    // Zero-displacement jump triggers Janome thread trim.
                    stitch_bytes.extend_from_slice(&[0x80, 0x02, 0x00, 0x00]);
                }
                StitchOp::Stop | StitchOp::ColorChange { .. } | StitchOp::End => {}
            }
        }
    }

    // End of embroidery marker.
    stitch_bytes.extend_from_slice(&[0x80, 0x10]);

    let thread_count = thread_ids.len() as u32;
    let stitch_offset = (JEF_FIXED_HEADER_LEN as u32) + 8 * thread_count;
    let point_count = (stitch_bytes.len() / 2) as u32;

    let ext_left = (-min_x).max(0);
    let ext_right = max_x.max(0);
    let ext_top = max_y.max(0);
    let ext_bottom = (-min_y).max(0);

    let width_mm = tenths_to_mm(max_x - min_x);
    let height_mm = tenths_to_mm(max_y - min_y);
    let hoop_code = select_janome_hoop_code(width_mm, height_mm);

    let mut out = Vec::with_capacity(stitch_offset as usize + stitch_bytes.len());
    out.extend_from_slice(&stitch_offset.to_le_bytes()); // 0..4
    out.extend_from_slice(&0x0000_0014u32.to_le_bytes()); // 4..8 flags
    out.extend_from_slice(JEF_TIMESTAMP); // 8..22 (14 bytes YYYYMMDDHHMMSS)
    out.extend_from_slice(&[0x00, 0x00]); // 22..24 padding
    out.extend_from_slice(&thread_count.to_le_bytes()); // 24..28
    out.extend_from_slice(&point_count.to_le_bytes()); // 28..32
    out.extend_from_slice(&hoop_code.to_le_bytes()); // 32..36

    // 36..52: Design extents from center (-X, +Y, +X, -Y)
    out.extend_from_slice(&ext_left.to_le_bytes());
    out.extend_from_slice(&ext_top.to_le_bytes());
    out.extend_from_slice(&ext_right.to_le_bytes());
    out.extend_from_slice(&ext_bottom.to_le_bytes());

    // 52..116: 4 Janome hoop margin slots (A: 126x110, C: 50x50, B: 140x200, D: 200x200)
    write_hoop_margin_block(&mut out, 630, 550, ext_left, ext_top, ext_right, ext_bottom);
    write_hoop_margin_block(&mut out, 250, 250, ext_left, ext_top, ext_right, ext_bottom);
    write_hoop_margin_block(
        &mut out, 700, 1000, ext_left, ext_top, ext_right, ext_bottom,
    );
    write_hoop_margin_block(
        &mut out, 1000, 1000, ext_left, ext_top, ext_right, ext_bottom,
    );

    debug_assert_eq!(out.len(), JEF_FIXED_HEADER_LEN);

    // Thread color ID table (4 bytes per thread).
    for &tid in &thread_ids {
        out.extend_from_slice(&tid.to_le_bytes());
    }
    // Thread type table (0x0000000D per thread).
    for _ in 0..thread_ids.len() {
        out.extend_from_slice(&0x0000_000Du32.to_le_bytes());
    }

    debug_assert_eq!(out.len(), stitch_offset as usize);

    // Stitch stream.
    out.extend_from_slice(&stitch_bytes);
    Ok(out)
}

/// Decode a Janome `.JEF` binary file into a `CompiledPlan`.
/// Safely handles corrupted, truncated, or adversarial inputs with zero panics.
pub fn decode_jef(bytes: &[u8]) -> TambourResult<CompiledPlan> {
    if bytes.len() < JEF_FIXED_HEADER_LEN {
        return Err(format_err(
            "jef",
            format!(
                "File too short for Janome JEF header ({} bytes, need at least {JEF_FIXED_HEADER_LEN})",
                bytes.len()
            ),
        ));
    }

    let mut r = ByteReader::new(bytes, "jef");
    let stitch_offset = r.read_u32_le()? as usize;
    let _flags = r.read_u32_le()?;
    let _datetime = r.read_bytes(16)?;
    let thread_count = r.read_u32_le()? as usize;
    let _point_count = r.read_u32_le()?;
    let hoop_code = r.read_u32_le()?;

    if stitch_offset < JEF_FIXED_HEADER_LEN || stitch_offset > bytes.len() {
        return Err(format_err(
            "jef",
            format!(
                "Invalid JEF stitch offset {stitch_offset} for file size {}",
                bytes.len()
            ),
        ));
    }
    if thread_count > MAX_COLOR_STOPS {
        return Err(format_err(
            "jef",
            format!("JEF thread count {thread_count} exceeds safety limit {MAX_COLOR_STOPS}"),
        ));
    }
    let color_table_end = JEF_FIXED_HEADER_LEN
        .checked_add(thread_count.saturating_mul(4))
        .ok_or_else(|| format_err("jef", "JEF color table size overflow"))?;
    if color_table_end > stitch_offset {
        return Err(format_err(
            "jef",
            "JEF thread color table extends past stitch offset",
        ));
    }

    // Read Janome thread color IDs.
    r.seek(JEF_FIXED_HEADER_LEN)?;
    let mut palette: Vec<ThreadColor> = Vec::with_capacity(thread_count.max(1));
    for i in 0..thread_count {
        let color_id = r.read_u32_le()?;
        palette.push(janome_jef_thread(color_id, i));
    }
    if palette.is_empty() {
        palette.push(janome_jef_thread(1, 0));
    }

    // Decode stitch stream.
    r.seek(stitch_offset)?;
    let mut stitches: Vec<CompiledStitch> = Vec::with_capacity(4096);
    let mut x_tenths: i32 = 0;
    let mut y_tenths: i32 = 0;
    let mut thread_index: usize = 0;

    while r.remaining() >= 2 && stitches.len() < MAX_DECODED_STITCHES {
        let b0 = r.read_u8()?;
        let b1 = r.read_u8()?;

        if b0 == 0x80 {
            match b1 {
                0x01 => {
                    // Color change: consume optional canonical trailing `0x00 0x00`.
                    if let Some(next) = r.peek_slice(2)
                        && next == [0x00, 0x00]
                    {
                        let _ = r.skip(2);
                    }
                    thread_index = thread_index.saturating_add(1);
                    stitches.push(CompiledStitch::color_change(
                        tenths_to_mm(x_tenths),
                        tenths_to_mm(y_tenths),
                        thread_index,
                    ));
                }
                0x02 | 0x04 => {
                    if r.remaining() < 2 {
                        break;
                    }
                    let dx = i32::from(r.read_i8()?);
                    let dy = i32::from(r.read_i8()?);
                    x_tenths = x_tenths.saturating_add(dx);
                    y_tenths = y_tenths.saturating_add(dy);
                    if dx == 0 && dy == 0 {
                        stitches.push(CompiledStitch::trim(
                            tenths_to_mm(x_tenths),
                            tenths_to_mm(y_tenths),
                            None,
                        ));
                    } else {
                        stitches.push(CompiledStitch::jump(
                            tenths_to_mm(x_tenths),
                            tenths_to_mm(y_tenths),
                            None,
                        ));
                    }
                }
                0x10 => {
                    stitches.push(CompiledStitch::end(
                        tenths_to_mm(x_tenths),
                        tenths_to_mm(y_tenths),
                    ));
                    break;
                }
                _ => {
                    // Unknown JEF extended control byte; consume safely without panicking.
                }
            }
        } else {
            let dx = i32::from(b0 as i8);
            let dy = i32::from(b1 as i8);
            x_tenths = x_tenths.saturating_add(dx);
            y_tenths = y_tenths.saturating_add(dy);
            stitches.push(CompiledStitch::normal(
                tenths_to_mm(x_tenths),
                tenths_to_mm(y_tenths),
                None,
                false,
            ));
        }
    }

    let hoop = if hoop_code <= 4 {
        Some(janome_hoop_spec(hoop_code))
    } else {
        None
    };

    Ok(build_compiled_plan(
        "Imported JEF",
        stitches,
        palette,
        hoop,
        FabricType::RawLinen,
    ))
}
