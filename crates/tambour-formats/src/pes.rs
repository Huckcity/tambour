//! Brother / Babylock `.PES` (v1–v6) and `.PEC` binary embroidery codec.
//!
//! Encoder writes universally compatible `#PES0001` with:
//! - Valid PEC offset pointer (`u32 LE`).
//! - Authentic PEC header (`LA:` design name, 65-color Brother palette index table).
//! - PEC graphic header (`0x31 0xFF 0xF0`, width/height in 0.1 mm).
//! - Exact PEC variable-length stitch stream (7-bit short deltas `[-63, +63]`,
//!   12-bit signed deltas `0x80`/`0x90` jump/`0xA0` trim, `0xFE 0xB0` color changes, `0xFF` EOF).
//! - Valid 48×38 1-bit monochrome thumbnail graphics (composite + per color stop).
//!
//! Decoder supports `#PES0001`–`#PES0060` (including v6 embedded RGB thread extraction)
//! and raw `#PEC0001` files safely with zero panics.

use tambour_model::{
    CompiledPlan, CompiledStitch, FabricType, HoopSpec, StitchOp, TambourResult, ThreadBrand,
    ThreadColor,
};

use crate::common::{
    ByteReader, MAX_COLOR_STOPS, MAX_DECODED_STITCHES, build_compiled_plan, format_err,
    latin1_trimmed, mm_to_tenths, sanitize_ascii_label, split_delta, split_plan_into_color_blocks,
    tenths_to_mm,
};
use crate::palettes::{brother_pec_thread, thread_to_brother_pec_index};

const PEC_GRAPHIC_W: usize = 48;
const PEC_GRAPHIC_H: usize = 38;
const PEC_GRAPHIC_ROW_BYTES: usize = PEC_GRAPHIC_W / 8; // 6
const PEC_GRAPHIC_BYTES: usize = PEC_GRAPHIC_ROW_BYTES * PEC_GRAPHIC_H; // 228

/// Maximum single step for PEC jump splitting (12.7 mm keeps all Brother machines happy;
/// PEC 12-bit encoding supports up to ±2047 tenths = ±204.7 mm).
const PEC_JUMP_SPLIT_LIMIT: i32 = 127;

/// Maximum short 7-bit signed PEC stitch delta (`[-63, +63]` tenths of mm).
const PEC_SHORT_MAX: i32 = 63;

/// Maximum 12-bit signed PEC delta (`[-2047, +2047]` tenths of mm).
const PEC_LONG_MAX: i32 = 2047;

/// Encode one PEC coordinate axis value as either 7-bit short or 12-bit long form.
#[inline]
fn encode_pec_value(out: &mut Vec<u8>, value: i32, flag: u8, force_long: bool) {
    if !force_long && flag == 0 && (-PEC_SHORT_MAX..=PEC_SHORT_MAX).contains(&value) {
        let byte = if value < 0 {
            (value + 128) as u8
        } else {
            value as u8
        };
        out.push(byte & 0x7F);
    } else {
        let clamped = value.clamp(-PEC_LONG_MAX, PEC_LONG_MAX);
        let u = (clamped & 0x0FFF) as u16;
        let hi = 0x80 | flag | (((u >> 8) as u8) & 0x0F);
        let lo = (u & 0xFF) as u8;
        out.push(hi);
        out.push(lo);
    }
}

/// Encode a single `(dx, dy)` pair in PEC Y-down tenths of mm with optional jump (`0x10`) or trim (`0x20`) flag.
fn encode_pec_pair(out: &mut Vec<u8>, dx: i32, dy: i32, flag: u8) {
    let force_long = flag != 0;
    encode_pec_value(out, dx, flag, force_long);
    encode_pec_value(out, dy, flag, force_long);
}

type ThumbSegment = ((i32, i32), (i32, i32));

/// Rasterize a set of normal stitch points (in Tambour Y-up tenths) into a 48×38 1-bit monochrome PEC graphic.
fn render_pec_thumbnail(
    segments: &[ThumbSegment],
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
) -> [u8; PEC_GRAPHIC_BYTES] {
    let mut bitmap = [0u8; PEC_GRAPHIC_BYTES];
    let w = (max_x - min_x).max(1) as f64;
    let h = (max_y - min_y).max(1) as f64;
    let usable_w = (PEC_GRAPHIC_W - 4) as f64;
    let usable_h = (PEC_GRAPHIC_H - 4) as f64;
    let scale = (usable_w / w).min(usable_h / h);
    let ox = 2.0 + 0.5 * (usable_w - w * scale);
    let oy = 2.0 + 0.5 * (usable_h - h * scale);

    let map_pt = |x: i32, y: i32| -> (i32, i32) {
        let px = (ox + (f64::from(x - min_x)) * scale).round() as i32;
        // Flip Y for top-down bitmap rows
        let py = (oy + (f64::from(max_y - y)) * scale).round() as i32;
        (
            px.clamp(0, (PEC_GRAPHIC_W - 1) as i32),
            py.clamp(0, (PEC_GRAPHIC_H - 1) as i32),
        )
    };

    let mut set_px = |x: i32, y: i32| {
        if x >= 0 && x < PEC_GRAPHIC_W as i32 && y >= 0 && y < PEC_GRAPHIC_H as i32 {
            let ux = x as usize;
            let uy = y as usize;
            bitmap[uy * PEC_GRAPHIC_ROW_BYTES + (ux / 8)] |= 1u8 << (ux % 8);
        }
    };

    for &((x0, y0), (x1, y1)) in segments {
        let (mut cx, mut cy) = map_pt(x0, y0);
        let (tx, ty) = map_pt(x1, y1);
        let dx = (tx - cx).abs();
        let dy = -(ty - cy).abs();
        let sx = if cx < tx { 1 } else { -1 };
        let sy = if cy < ty { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            set_px(cx, cy);
            if cx == tx && cy == ty {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                cx += sx;
            }
            if e2 <= dx {
                err += dx;
                cy += sy;
            }
        }
    }

    bitmap
}

/// Encode a `CompiledPlan` into a universally accepted `#PES0001` Brother/Babylock file.
pub fn encode_pes(plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
    let blocks = split_plan_into_color_blocks(plan);

    // Collect color indices (1..=64) for PEC header.
    let mut color_indices: Vec<u8> = if blocks.is_empty() {
        vec![1]
    } else {
        blocks
            .iter()
            .take(128)
            .map(|b| thread_to_brother_pec_index(&b.thread))
            .collect()
    };
    if color_indices.is_empty() {
        color_indices.push(1);
    }

    // Build PEC stitch stream (PEC coordinates are Y-down in 0.1 mm).
    let mut stitch_bytes: Vec<u8> = Vec::with_capacity(plan.stitches.len() * 2 + 32);
    let mut cur_x: i32 = 0; // Tambour X tenths
    let mut cur_y: i32 = 0; // Tambour Y tenths
    let mut min_x: i32 = 0;
    let mut max_x: i32 = 0;
    let mut min_y: i32 = 0;
    let mut max_y: i32 = 0;
    let mut has_bounds = false;
    let mut has_stitched = false;
    let mut color_toggle: u8 = 0x02;

    let mut all_segments: Vec<ThumbSegment> = Vec::new();
    let mut block_segments: Vec<Vec<ThumbSegment>> = Vec::with_capacity(blocks.len());

    let mut include_pt = |x: i32, y: i32| {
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

    for (block_idx, block) in blocks.iter().take(128).enumerate() {
        if block_idx > 0 {
            // PEC color change: 0xFE 0xB0 <alternating 0x02 / 0x01>
            stitch_bytes.push(0xFE);
            stitch_bytes.push(0xB0);
            stitch_bytes.push(color_toggle);
            color_toggle = if color_toggle == 0x02 { 0x01 } else { 0x02 };
        }

        let mut segs_this_block = Vec::new();
        let mut prev_normal: Option<(i32, i32)> = None;

        for st in &block.stitches {
            let tx = mm_to_tenths(st.x);
            let ty = mm_to_tenths(st.y);

            match st.op {
                StitchOp::Normal => {
                    let dx = tx - cur_x;
                    let dy = ty - cur_y;
                    if !has_stitched {
                        if dx != 0 || dy != 0 {
                            for (sx, sy) in split_delta(dx, dy, PEC_JUMP_SPLIT_LIMIT) {
                                encode_pec_pair(&mut stitch_bytes, sx, -sy, 0x10);
                                cur_x += sx;
                                cur_y += sy;
                            }
                        }
                        encode_pec_pair(&mut stitch_bytes, 0, 0, 0x00);
                        include_pt(cur_x, cur_y);
                        prev_normal = Some((cur_x, cur_y));
                        has_stitched = true;
                    } else if dx.abs() <= PEC_LONG_MAX && dy.abs() <= PEC_LONG_MAX {
                        // Normal stitch; PEC 7-bit short or 12-bit long.
                        if dx.abs() <= PEC_JUMP_SPLIT_LIMIT && dy.abs() <= PEC_JUMP_SPLIT_LIMIT {
                            encode_pec_pair(&mut stitch_bytes, dx, -dy, 0x00);
                            cur_x += dx;
                            cur_y += dy;
                        } else {
                            let steps = split_delta(dx, dy, PEC_JUMP_SPLIT_LIMIT);
                            let last = steps.len().saturating_sub(1);
                            for (i, (sx, sy)) in steps.into_iter().enumerate() {
                                let flag = if i == last { 0x00 } else { 0x10 };
                                encode_pec_pair(&mut stitch_bytes, sx, -sy, flag);
                                cur_x += sx;
                                cur_y += sy;
                            }
                        }
                        include_pt(cur_x, cur_y);
                        if let Some(p) = prev_normal {
                            segs_this_block.push((p, (cur_x, cur_y)));
                            all_segments.push((p, (cur_x, cur_y)));
                        }
                        prev_normal = Some((cur_x, cur_y));
                    } else {
                        let steps = split_delta(dx, dy, PEC_JUMP_SPLIT_LIMIT);
                        let last = steps.len().saturating_sub(1);
                        for (i, (sx, sy)) in steps.into_iter().enumerate() {
                            let flag = if i == last { 0x00 } else { 0x10 };
                            encode_pec_pair(&mut stitch_bytes, sx, -sy, flag);
                            cur_x += sx;
                            cur_y += sy;
                        }
                        include_pt(cur_x, cur_y);
                        prev_normal = Some((cur_x, cur_y));
                    }
                }
                StitchOp::Jump => {
                    let dx = tx - cur_x;
                    let dy = ty - cur_y;
                    if dx != 0 || dy != 0 {
                        for (sx, sy) in split_delta(dx, dy, PEC_JUMP_SPLIT_LIMIT) {
                            encode_pec_pair(&mut stitch_bytes, sx, -sy, 0x10);
                            cur_x += sx;
                            cur_y += sy;
                        }
                    }
                    prev_normal = None;
                }
                StitchOp::Trim => {
                    let dx = tx - cur_x;
                    let dy = ty - cur_y;
                    if dx != 0 || dy != 0 {
                        for (sx, sy) in split_delta(dx, dy, PEC_JUMP_SPLIT_LIMIT) {
                            encode_pec_pair(&mut stitch_bytes, sx, -sy, 0x10);
                            cur_x += sx;
                            cur_y += sy;
                        }
                    }
                    encode_pec_pair(&mut stitch_bytes, 0, 0, 0x20);
                    prev_normal = None;
                }
                StitchOp::Stop => {
                    prev_normal = None;
                }
                StitchOp::ColorChange { .. } | StitchOp::End => {}
            }
        }
        block_segments.push(segs_this_block);
    }

    // PEC stitch stream EOF marker.
    stitch_bytes.push(0xFF);

    let width_tenths = (max_x - min_x).clamp(0, u16::MAX as i32) as u16;
    let height_tenths = (max_y - min_y).clamp(0, u16::MAX as i32) as u16;
    let hoop_large = u16::from(width_tenths > 1000 || height_tenths > 1000);

    // Build #PES0001 header (22 bytes total, pec_offset = 22).
    let pec_offset: u32 = 22;
    let mut out = Vec::with_capacity(
        pec_offset as usize
            + 532
            + stitch_bytes.len()
            + (1 + color_indices.len()) * PEC_GRAPHIC_BYTES,
    );
    out.extend_from_slice(b"#PES0001");
    out.extend_from_slice(&pec_offset.to_le_bytes());
    out.extend_from_slice(&hoop_large.to_le_bytes()); // hoop size: 0=100x100, 1=130x180
    out.extend_from_slice(&1u16.to_le_bytes()); // sub-version / scale-to-fit
    out.extend_from_slice(&0u16.to_le_bytes()); // CEmbOne object count = 0
    out.extend_from_slice(&0xFFFFu16.to_le_bytes()); // section sentinel
    out.extend_from_slice(&0u16.to_le_bytes());

    // Build 512-byte PEC header starting at `pec_offset`.
    let mut pec_hdr = [b' '; 512];
    let label = sanitize_ascii_label(&plan.title, 16);
    pec_hdr[0..3].copy_from_slice(b"LA:");
    let lb = label.as_bytes();
    pec_hdr[3..3 + lb.len()].copy_from_slice(lb);
    pec_hdr[19] = 0x0D;
    // Bytes 20..32 are spaces (0x20)
    pec_hdr[32] = 0xFF;
    pec_hdr[33] = 0x00;
    pec_hdr[34] = PEC_GRAPHIC_ROW_BYTES as u8; // 0x06 (48px)
    pec_hdr[35] = PEC_GRAPHIC_H as u8; // 0x26 (38px)
    // Bytes 36..48 are spaces (0x20)
    pec_hdr[48] = (color_indices.len().saturating_sub(1)) as u8;
    for (i, &ci) in color_indices.iter().enumerate() {
        pec_hdr[49 + i] = ci;
    }
    out.extend_from_slice(&pec_hdr);

    // 20-byte PEC graphic & stitch header (PEC relative offsets 512..532).
    // Graphic offset from PEC+512 to thumbnail start = 20 + stitch_bytes.len().
    let graphic_offset: u32 = (20 + stitch_bytes.len()).min(0x00FF_FFFF) as u32;
    out.extend_from_slice(&[0x00, 0x00]); // 512..514
    out.push((graphic_offset & 0xFF) as u8); // 514
    out.push(((graphic_offset >> 8) & 0xFF) as u8); // 515
    out.push(((graphic_offset >> 16) & 0xFF) as u8); // 516
    out.extend_from_slice(&[0x31, 0xFF, 0xF0]); // 517..520 magic signature
    out.extend_from_slice(&width_tenths.to_le_bytes()); // 520..522
    out.extend_from_slice(&height_tenths.to_le_bytes()); // 522..524
    out.extend_from_slice(&480u16.to_le_bytes()); // 524..526 (0x01E0)
    out.extend_from_slice(&432u16.to_le_bytes()); // 526..528 (0x01B0)

    let x_start_field = 0x9000u16 | (((-min_x) & 0x0FFF) as u16);
    let y_start_field = 0x9000u16 | (((max_y) & 0x0FFF) as u16);
    out.extend_from_slice(&x_start_field.to_be_bytes()); // 528..530
    out.extend_from_slice(&y_start_field.to_be_bytes()); // 530..532

    // Stitch stream (starts at PEC + 532, ends with 0xFF).
    out.extend_from_slice(&stitch_bytes);

    // Composite 48×38 monochrome thumbnail (228 bytes).
    let composite = render_pec_thumbnail(&all_segments, min_x, max_x, min_y, max_y);
    out.extend_from_slice(&composite);

    // Per-color-stop 48×38 monochrome thumbnails (228 bytes each).
    if block_segments.is_empty() {
        out.extend_from_slice(&[0u8; PEC_GRAPHIC_BYTES]);
    } else {
        for segs in &block_segments {
            let thumb = render_pec_thumbnail(segs, min_x, max_x, min_y, max_y);
            out.extend_from_slice(&thumb);
        }
    }

    Ok(out)
}

/// Attempt to extract embedded RGB thread entries from a `#PES0060` (v6) header.
/// Returns `None` cleanly if the header layout does not contain valid v6 thread entries.
fn try_parse_pes_v6_threads(bytes: &[u8], pec_offset: usize) -> Option<Vec<ThreadColor>> {
    if pec_offset <= 48 || pec_offset > bytes.len() {
        return None;
    }
    let mut r = ByteReader::new(&bytes[..pec_offset], "pes");
    r.seek(12).ok()?;
    let _hoop = r.read_u16_le().ok()?;
    let _sub = r.read_u16_le().ok()?;

    // PES v6 carries 8 length-prefixed ASCII strings (design name, category, author, keywords, comments...).
    for _ in 0..8 {
        let slen = usize::from(r.read_u8().ok()?);
        r.skip(slen).ok()?;
    }

    // Optimize hoop change / design page metadata block (v6 fixed header varies slightly across builds);
    // scan conservatively for the thread table only if exact v6 fixed fields validate.
    if r.remaining() < 48 {
        return None;
    }
    // Skip v6 page setup: 2 (optimize) + 2 (custom page) + 2 (width) + 2 (height) + 2 (bg) + 2 (fg)
    // + 2 (show grid) + 2 (grid) + 2 (centered) + 2 (hoop) + 2*4 (margins) + 2 (use_bg) + 1 (fill_type)
    // + 1 (bg_color) + 2 (hoop_rot) + 4*2 (affines) = 42 bytes -> check thread_count u16 LE.
    // Because v6 revisions (0060) differ in optional background-image strings, probe safely.
    let probe_start = r.pos();
    for offset in [0usize, 26, 36, 40, 42, 44, 46, 48] {
        let pos = probe_start.saturating_add(offset);
        if pos + 2 > pec_offset {
            continue;
        }
        let mut pr = ByteReader::new(&bytes[..pec_offset], "pes");
        if pr.seek(pos).is_err() {
            continue;
        }
        let Ok(count) = pr.read_u16_le() else {
            continue;
        };
        if count == 0 || usize::from(count) > 128 {
            continue;
        }
        let mut parsed = Vec::with_capacity(usize::from(count));
        let mut ok = true;
        for idx in 0..usize::from(count) {
            let Ok(code_len) = pr.read_u8() else {
                ok = false;
                break;
            };
            if code_len > 32 {
                ok = false;
                break;
            }
            let Ok(code_raw) = pr.read_bytes(usize::from(code_len)) else {
                ok = false;
                break;
            };
            let Ok(rgb) = pr.read_bytes(3) else {
                ok = false;
                break;
            };
            // 5 unknown bytes + 1-byte name len + name + 1-byte brand len + brand + 1-byte chart len + chart
            if pr.skip(5).is_err() {
                ok = false;
                break;
            }
            let Ok(name_len) = pr.read_u8() else {
                ok = false;
                break;
            };
            if name_len > 64 {
                ok = false;
                break;
            }
            let Ok(name_raw) = pr.read_bytes(usize::from(name_len)) else {
                ok = false;
                break;
            };
            let Ok(brand_len) = pr.read_u8() else {
                ok = false;
                break;
            };
            if brand_len > 64 {
                ok = false;
                break;
            }
            let Ok(_brand_raw) = pr.read_bytes(usize::from(brand_len)) else {
                ok = false;
                break;
            };
            let Ok(chart_len) = pr.read_u8() else {
                ok = false;
                break;
            };
            if chart_len > 64 {
                ok = false;
                break;
            }
            if pr.skip(usize::from(chart_len)).is_err() {
                ok = false;
                break;
            }
            let code = latin1_trimmed(code_raw);
            let name = latin1_trimmed(name_raw);
            if name.is_empty() && code.is_empty() {
                ok = false;
                break;
            }
            parsed.push(ThreadColor::new(
                format!("pes6_{idx}"),
                ThreadBrand::BrotherEmbroidery,
                if code.is_empty() {
                    format!("{idx:03}")
                } else {
                    code
                },
                if name.is_empty() {
                    format!("Thread {}", idx + 1)
                } else {
                    name
                },
                rgb[0],
                rgb[1],
                rgb[2],
            ));
        }
        if ok && !parsed.is_empty() {
            return Some(parsed);
        }
    }
    None
}

/// Decode a single PEC coordinate value (7-bit signed short or 12-bit signed long).
/// Returns `(delta_tenths, is_jump, is_trim)`.
fn read_pec_coord(r: &mut ByteReader<'_>) -> TambourResult<(i32, bool, bool)> {
    let b0 = r.read_u8()?;
    if (b0 & 0x80) != 0 {
        let b1 = r.read_u8()?;
        let is_jump = (b0 & 0x10) != 0;
        let is_trim = (b0 & 0x20) != 0;
        let raw = ((i32::from(b0 & 0x0F)) << 8) | i32::from(b1);
        let val = if raw >= 2048 { raw - 4096 } else { raw };
        Ok((val, is_jump, is_trim))
    } else {
        let val = if b0 >= 64 {
            i32::from(b0) - 128
        } else {
            i32::from(b0)
        };
        Ok((val, false, false))
    }
}

/// Decode a Brother/Babylock `.PES` (v1–v6) or raw `.PEC` binary file into a `CompiledPlan`.
/// Safely rejects malformed or truncated files with zero panics.
pub fn decode_pes(bytes: &[u8]) -> TambourResult<CompiledPlan> {
    if bytes.len() < 12 {
        return Err(format_err("pes", "File too short for PES/PEC header"));
    }

    let (pec_start, v6_threads, hoop_hint) = if bytes.starts_with(b"#PES00") {
        let ver_digits = &bytes[4..8];
        if !ver_digits.iter().all(|b| b.is_ascii_digit()) {
            return Err(format_err("pes", "Invalid PES version tag"));
        }
        let version: u32 = std::str::from_utf8(ver_digits)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if version == 0 || version > 60 {
            return Err(format_err(
                "pes",
                format!("Unsupported PES version #PES{version:04}"),
            ));
        }

        let mut hdr = ByteReader::new(bytes, "pes");
        hdr.seek(8)?;
        let pec_offset = hdr.read_u32_le()? as usize;
        if pec_offset < 12 || pec_offset >= bytes.len() {
            return Err(format_err(
                "pes",
                format!("Invalid PEC section offset {pec_offset}"),
            ));
        }
        let hoop_code = hdr.read_u16_le().unwrap_or(0);
        let hoop_hint = if hoop_code == 1 {
            Some(HoopSpec::hoop_130x180())
        } else {
            None
        };
        let v6_threads = if version >= 60 {
            try_parse_pes_v6_threads(bytes, pec_offset)
        } else {
            None
        };
        (pec_offset, v6_threads, hoop_hint)
    } else if bytes.starts_with(b"#PEC0001") {
        (8usize, None, None)
    } else if bytes.starts_with(b"LA:") {
        (0usize, None, None)
    } else {
        return Err(format_err(
            "pes",
            "Missing #PES00xx or #PEC0001 magic signature",
        ));
    };

    // Validate PEC header + 20-byte graphic header (532 bytes minimum).
    let stitch_start = pec_start
        .checked_add(532)
        .ok_or_else(|| format_err("pes", "PEC offset overflow"))?;
    if stitch_start > bytes.len() {
        return Err(format_err(
            "pes",
            "Truncated PEC header (need at least 532 bytes from PEC start)",
        ));
    }

    let pec = &bytes[pec_start..];
    let title = if pec.starts_with(b"LA:") {
        let raw = latin1_trimmed(&pec[3..19]);
        if raw.is_empty() {
            "Imported PES".to_string()
        } else {
            raw
        }
    } else {
        "Imported PES".to_string()
    };

    // Read PEC color table (byte 48 = count - 1, bytes 49..49+count = Brother indices).
    let color_count = (usize::from(pec[48]) + 1).min(MAX_COLOR_STOPS).min(463);
    let mut pec_palette: Vec<ThreadColor> = Vec::with_capacity(color_count);
    for i in 0..color_count {
        let color_idx = pec[49 + i];
        if let Some(ref v6) = v6_threads
            && let Some(t) = v6.get(i)
        {
            pec_palette.push(t.clone());
        } else {
            pec_palette.push(brother_pec_thread(color_idx, i));
        }
    }

    // Decode PEC stitch stream starting at `pec_start + 532`.
    let mut r = ByteReader::new(bytes, "pes");
    r.seek(stitch_start)?;

    let mut stitches: Vec<CompiledStitch> = Vec::with_capacity(4096);
    let mut x_tenths: i32 = 0;
    let mut y_tenths: i32 = 0;
    let mut thread_index: usize = 0;

    while r.remaining() > 0 && stitches.len() < MAX_DECODED_STITCHES {
        let Some(peek0) = r.peek_u8() else {
            break;
        };

        // 0xFF = End of PEC stitch stream.
        if peek0 == 0xFF {
            stitches.push(CompiledStitch::end(
                tenths_to_mm(x_tenths),
                tenths_to_mm(y_tenths),
            ));
            break;
        }

        // 0xFE 0xB0 <toggle> = Color change.
        if peek0 == 0xFE {
            if let Some(slice) = r.peek_slice(3)
                && slice[1] == 0xB0
            {
                let _ = r.skip(3);
                thread_index = thread_index.saturating_add(1);
                stitches.push(CompiledStitch::color_change(
                    tenths_to_mm(x_tenths),
                    tenths_to_mm(y_tenths),
                    thread_index,
                ));
                continue;
            }
            // Truncated or stray 0xFE: stop cleanly.
            break;
        }

        let Ok((dx, jx, tx)) = read_pec_coord(&mut r) else {
            break;
        };
        let Ok((dy_down, jy, ty)) = read_pec_coord(&mut r) else {
            break;
        };

        let is_trim = tx || ty;
        let is_jump = jx || jy;

        // Flip PEC Y-down to Tambour Y-up.
        x_tenths = x_tenths.saturating_add(dx);
        y_tenths = y_tenths.saturating_sub(dy_down);

        if is_trim {
            stitches.push(CompiledStitch::trim(
                tenths_to_mm(x_tenths),
                tenths_to_mm(y_tenths),
                None,
            ));
        } else if is_jump {
            stitches.push(CompiledStitch::jump(
                tenths_to_mm(x_tenths),
                tenths_to_mm(y_tenths),
                None,
            ));
        } else {
            stitches.push(CompiledStitch::normal(
                tenths_to_mm(x_tenths),
                tenths_to_mm(y_tenths),
                None,
                false,
            ));
        }
    }

    Ok(build_compiled_plan(
        title,
        stitches,
        pec_palette,
        hoop_hint,
        FabricType::RawLinen,
    ))
}
