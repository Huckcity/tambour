//! Husqvarna Viking / Pfaff `.VP3` hierarchical big-endian binary embroidery codec.
//!
//! Specification implemented:
//! - Exact `%vsm%\0` magic header + UTF-16BE production notes string.
//! - Big-endian hierarchical block tree:
//!   - `0x00 0x02 0x00` outer file/design block with bounds in 0.001 mm (micrometers).
//!   - `0x00 0x03 0x00` design/hoop block with center, extents, transform, `xxPP`, title.
//!   - `0x00 0x05 0x00` color block carrying true 24-bit RGB thread descriptors, weight,
//!     catalog code, thread name, and brand strings (decoder also supports direct `0x00 0x03 0x00`
//!     color blocks for maximum compatibility).
//!   - `0x00 0x01 0x00` stitch stream (`0x0A 0xF6 0x00` header, signed `i8` normal deltas,
//!     `0x80 0x01` 16-bit signed BE long jumps/deltas, `0x80 0x02` end of long/block,
//!     `0x80 0x03` trim).

use tambour_model::{
    CompiledPlan, CompiledStitch, FabricType, StitchOp, TambourResult, ThreadBrand, ThreadColor,
};

use crate::common::{
    ByteReader, ColorBlock, MAX_COLOR_STOPS, MAX_DECODED_STITCHES, build_compiled_plan, format_err,
    mm_to_microns, mm_to_tenths, sanitize_ascii_label, split_delta, split_plan_into_color_blocks,
    tenths_to_mm,
};

const VP3_MAGIC: &[u8; 6] = b"%vsm%\0";
const TAG_STITCH_BLOCK: [u8; 3] = [0x00, 0x01, 0x00];
const TAG_FILE_BLOCK: [u8; 3] = [0x00, 0x02, 0x00];
const TAG_DESIGN_BLOCK: [u8; 3] = [0x00, 0x03, 0x00];
const TAG_COLOR_BLOCK: [u8; 3] = [0x00, 0x05, 0x00];

/// Maximum single signed 8-bit normal stitch delta (`±12.7 mm`, avoiding `0x80`).
const VP3_SHORT_MAX: i32 = 127;

/// Maximum signed 16-bit jump delta (`±3200.0 mm`, safely within `i16`).
const VP3_LONG_MAX: i32 = 32_000;

fn write_utf16be_str(out: &mut Vec<u8>, s: &str) {
    let units: Vec<u16> = s.encode_utf16().collect();
    let byte_len = (units.len() * 2).min(u16::MAX as usize) as u16;
    out.extend_from_slice(&byte_len.to_be_bytes());
    for u in units.into_iter().take((byte_len / 2) as usize) {
        out.extend_from_slice(&u.to_be_bytes());
    }
}

fn write_ascii_u16be_str(out: &mut Vec<u8>, s: &str) {
    let clean = sanitize_ascii_label(s, 64);
    let b = clean.as_bytes();
    out.extend_from_slice(&(b.len() as u16).to_be_bytes());
    out.extend_from_slice(b);
}

fn write_vp3_long_move(out: &mut Vec<u8>, dx_tenths: i32, dy_down_tenths: i32) {
    for (sx, sy) in split_delta(dx_tenths, dy_down_tenths, VP3_LONG_MAX) {
        out.push(0x80);
        out.push(0x01);
        out.extend_from_slice(&(sx as i16).to_be_bytes());
        out.extend_from_slice(&(sy as i16).to_be_bytes());
        out.push(0x80);
        out.push(0x02);
    }
}

/// Encode one VP3 color block (`0x00 0x05 0x00`) including its embedded `0x00 0x01 0x00` stitch stream.
fn encode_vp3_color_block(
    block: &ColorBlock,
    center_x_tenths: i32,
    center_y_tenths: i32,
) -> Vec<u8> {
    // Determine starting coordinate (first stitch in this color block, relative to design center).
    let (start_x_tenths, start_y_tenths) = block
        .stitches
        .iter()
        .find(|s| matches!(s.op, StitchOp::Normal | StitchOp::Jump))
        .map(|s| (mm_to_tenths(s.x), mm_to_tenths(s.y)))
        .unwrap_or((center_x_tenths, center_y_tenths));

    // Build inner stitch stream bytes (0.1 mm deltas, Y-down in stream!).
    let mut stitch_body: Vec<u8> = Vec::with_capacity(block.stitches.len() * 2 + 16);
    stitch_body.extend_from_slice(&[0x0A, 0xF6, 0x00]); // VP3 stitch stream preamble

    let mut cur_x = start_x_tenths;
    let mut cur_y = start_y_tenths;
    let mut first_normal = true;

    for st in &block.stitches {
        let tx = mm_to_tenths(st.x);
        let ty = mm_to_tenths(st.y);

        match st.op {
            StitchOp::Normal => {
                let dx = tx - cur_x;
                let dy = ty - cur_y;
                if first_normal {
                    if dx != 0 || dy != 0 {
                        write_vp3_long_move(&mut stitch_body, dx, -dy);
                        cur_x += dx;
                        cur_y += dy;
                    }
                    // Anchor needle drop at start coordinate.
                    stitch_body.push(0);
                    stitch_body.push(0);
                    first_normal = false;
                } else if dx.abs() <= VP3_SHORT_MAX && dy.abs() <= VP3_SHORT_MAX {
                    stitch_body.push((dx as i8) as u8);
                    stitch_body.push(((-dy) as i8) as u8);
                    cur_x += dx;
                    cur_y += dy;
                } else {
                    // Long normal move: long jump steps + landing stitch.
                    write_vp3_long_move(&mut stitch_body, dx, -dy);
                    cur_x += dx;
                    cur_y += dy;
                    stitch_body.push(0);
                    stitch_body.push(0);
                }
            }
            StitchOp::Jump => {
                let dx = tx - cur_x;
                let dy = ty - cur_y;
                if dx != 0 || dy != 0 {
                    write_vp3_long_move(&mut stitch_body, dx, -dy);
                    cur_x += dx;
                    cur_y += dy;
                }
            }
            StitchOp::Trim => {
                let dx = tx - cur_x;
                let dy = ty - cur_y;
                if dx != 0 || dy != 0 {
                    write_vp3_long_move(&mut stitch_body, dx, -dy);
                    cur_x += dx;
                    cur_y += dy;
                }
                stitch_body.extend_from_slice(&[0x80, 0x03]);
            }
            StitchOp::Stop | StitchOp::ColorChange { .. } | StitchOp::End => {}
        }
    }

    // End of color block stitch stream marker.
    stitch_body.extend_from_slice(&[0x80, 0x02]);

    // Assemble color block payload (excluding tag + 4-byte length).
    let mut payload = Vec::with_capacity(128 + stitch_body.len());

    // Start position relative to design center in 0.001 mm (micrometers, Y-up).
    let start_rel_x_um = (start_x_tenths - center_x_tenths) * 100;
    let start_rel_y_um = (start_y_tenths - center_y_tenths) * 100;
    payload.extend_from_slice(&start_rel_x_um.to_be_bytes());
    payload.extend_from_slice(&start_rel_y_um.to_be_bytes());

    // Thread descriptor: 1 solid color.
    payload.push(0x01); // color count in gradient/thread
    payload.push(0x00); // transition byte
    payload.push(block.thread.r);
    payload.push(block.thread.g);
    payload.push(block.thread.b);
    payload.push(0x00); // parts
    payload.push(0x00); // color length
    let thread_type = match block.thread.brand {
        ThreadBrand::DmcCotton => 0x01,
        ThreadBrand::IsacordPoly => 0x0A,
        _ => 0x05, // Rayon
    };
    payload.push(thread_type);
    payload.push(block.thread.weight.max(12));

    write_ascii_u16be_str(&mut payload, &block.thread.code);
    write_ascii_u16be_str(&mut payload, &block.thread.name);
    write_ascii_u16be_str(&mut payload, block.thread.brand.display_name());

    // Shift from start to end of color block in 0.001 mm (Y-up).
    let shift_x_um = (cur_x - start_x_tenths) * 100;
    let shift_y_um = (cur_y - start_y_tenths) * 100;
    payload.extend_from_slice(&shift_x_um.to_be_bytes());
    payload.extend_from_slice(&shift_y_um.to_be_bytes());
    payload.push(0x00);

    // Stitch block (`0x00 0x01 0x00` + length + stitch_body).
    payload.extend_from_slice(&TAG_STITCH_BLOCK);
    payload.extend_from_slice(&(stitch_body.len() as u32).to_be_bytes());
    payload.extend_from_slice(&stitch_body);
    payload.push(0x00);

    let mut block_out = Vec::with_capacity(7 + payload.len());
    block_out.extend_from_slice(&TAG_COLOR_BLOCK);
    block_out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    block_out.extend_from_slice(&payload);
    block_out
}

/// Encode a `CompiledPlan` into a Husqvarna Viking / Pfaff `.VP3` binary file.
pub fn encode_vp3(plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
    let mut blocks = split_plan_into_color_blocks(plan);
    if blocks.is_empty() {
        blocks.push(ColorBlock {
            thread: plan
                .palette
                .first()
                .cloned()
                .unwrap_or_else(|| ThreadColor::default_palette()[0].clone()),
            stitches: Vec::new(),
        });
    }
    blocks.truncate(MAX_COLOR_STOPS);

    // Compute exact design bounds in 0.1 mm and 0.001 mm.
    let mut min_x_t = i32::MAX;
    let mut max_x_t = i32::MIN;
    let mut min_y_t = i32::MAX;
    let mut max_y_t = i32::MIN;
    for b in &blocks {
        for s in &b.stitches {
            if matches!(s.op, StitchOp::Normal) {
                let x = mm_to_tenths(s.x);
                let y = mm_to_tenths(s.y);
                min_x_t = min_x_t.min(x);
                max_x_t = max_x_t.max(x);
                min_y_t = min_y_t.min(y);
                max_y_t = max_y_t.max(y);
            }
        }
    }
    if min_x_t > max_x_t {
        min_x_t = 0;
        max_x_t = 0;
        min_y_t = 0;
        max_y_t = 0;
    }

    let center_x_t = (min_x_t + max_x_t) / 2;
    let center_y_t = (min_y_t + max_y_t) / 2;
    let center_x_um = center_x_t * 100;
    let center_y_um = center_y_t * 100;
    let min_x_um = mm_to_microns(tenths_to_mm(min_x_t));
    let max_x_um = mm_to_microns(tenths_to_mm(max_x_t));
    let min_y_um = mm_to_microns(tenths_to_mm(min_y_t));
    let max_y_um = mm_to_microns(tenths_to_mm(max_y_t));
    let width_um = (max_x_um - min_x_um).max(0);
    let height_um = (max_y_um - min_y_um).max(0);
    let half_left_um = (center_x_um - min_x_um).max(0);
    let half_right_um = (max_x_um - center_x_um).max(0);
    let half_bottom_um = (center_y_um - min_y_um).max(0);
    let half_top_um = (max_y_um - center_y_um).max(0);

    // Encode all color blocks (`0x00 0x05 0x00`).
    let mut color_blocks_buf = Vec::new();
    for blk in &blocks {
        color_blocks_buf.extend_from_slice(&encode_vp3_color_block(blk, center_x_t, center_y_t));
    }

    // Build `0x00 0x03 0x00` Design Block payload.
    let mut design_payload = Vec::with_capacity(256 + color_blocks_buf.len());
    design_payload.extend_from_slice(&center_x_um.to_be_bytes());
    design_payload.extend_from_slice(&center_y_um.to_be_bytes());
    design_payload.extend_from_slice(&[0x00, 0x00, 0x00]);
    design_payload.extend_from_slice(&half_left_um.to_be_bytes());
    design_payload.extend_from_slice(&half_right_um.to_be_bytes());
    design_payload.extend_from_slice(&half_bottom_um.to_be_bytes());
    design_payload.extend_from_slice(&half_top_um.to_be_bytes());
    design_payload.extend_from_slice(&width_um.to_be_bytes());
    design_payload.extend_from_slice(&height_um.to_be_bytes());
    write_utf16be_str(&mut design_payload, &plan.title);
    design_payload.extend_from_slice(&[0x64, 0x64]); // 100%, 100% scale
    // 2×2 fixed-point identity transform matrix (4096 = 1.0) + zeros.
    design_payload.extend_from_slice(&4096i32.to_be_bytes());
    design_payload.extend_from_slice(&0i32.to_be_bytes());
    design_payload.extend_from_slice(&0i32.to_be_bytes());
    design_payload.extend_from_slice(&4096i32.to_be_bytes());
    design_payload.extend_from_slice(b"xxPP");
    design_payload.extend_from_slice(&[0x01, 0x00]);
    write_utf16be_str(&mut design_payload, "Tambour Atelier");
    design_payload.extend_from_slice(&(blocks.len() as u16).to_be_bytes());
    design_payload.extend_from_slice(&color_blocks_buf);

    let mut design_block = Vec::with_capacity(7 + design_payload.len());
    design_block.extend_from_slice(&TAG_DESIGN_BLOCK);
    design_block.extend_from_slice(&(design_payload.len() as u32).to_be_bytes());
    design_block.extend_from_slice(&design_payload);

    // Build `0x00 0x02 0x00` Outer File/Design Wrapper Block payload.
    let mut file_payload = Vec::with_capacity(64 + design_block.len());
    write_utf16be_str(&mut file_payload, "");
    // Outer bounds in 0.001 mm: max_x, max_y, min_x, min_y
    file_payload.extend_from_slice(&max_x_um.to_be_bytes());
    file_payload.extend_from_slice(&max_y_um.to_be_bytes());
    file_payload.extend_from_slice(&min_x_um.to_be_bytes());
    file_payload.extend_from_slice(&min_y_um.to_be_bytes());
    file_payload.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    file_payload.extend_from_slice(&1u16.to_be_bytes()); // 1 design block
    file_payload.extend_from_slice(&design_block);

    let mut out = Vec::with_capacity(64 + file_payload.len());
    out.extend_from_slice(VP3_MAGIC);
    write_utf16be_str(&mut out, "Produced by Tambour (tambourstitch.com)");
    out.extend_from_slice(&TAG_FILE_BLOCK);
    out.extend_from_slice(&(file_payload.len() as u32).to_be_bytes());
    out.extend_from_slice(&file_payload);

    Ok(out)
}

fn brand_from_string(s: &str) -> ThreadBrand {
    let lower = s.to_ascii_lowercase();
    if lower.contains("madeira") {
        ThreadBrand::MadeiraRayon40
    } else if lower.contains("brother") {
        ThreadBrand::BrotherEmbroidery
    } else if lower.contains("sulky") {
        ThreadBrand::SulkyRayon
    } else if lower.contains("isacord") {
        ThreadBrand::IsacordPoly
    } else if lower.contains("dmc") {
        ThreadBrand::DmcCotton
    } else if lower.contains("gutermann") || lower.contains("gütermann") {
        ThreadBrand::Gutermann
    } else {
        ThreadBrand::Custom
    }
}

/// Decode a `0x00 0x01 0x00` VP3 stitch stream into `stitches`.
fn decode_vp3_stitch_stream(
    stream_bytes: &[u8],
    start_x_tenths: i32,
    start_y_tenths: i32,
    stitches: &mut Vec<CompiledStitch>,
) {
    let mut r = ByteReader::new(stream_bytes, "vp3");
    // Skip 3-byte preamble (`0x0A 0xF6 0x00` or similar) if present.
    if r.remaining() >= 3 {
        let _ = r.skip(3);
    }

    let mut x = start_x_tenths;
    let mut y = start_y_tenths;
    let mut long_mode = false;

    while r.remaining() >= 2 && stitches.len() < MAX_DECODED_STITCHES {
        let Ok(b0) = r.read_u8() else {
            break;
        };

        if b0 == 0x80 {
            let Ok(cmd) = r.read_u8() else {
                break;
            };
            match cmd {
                0x01 => {
                    long_mode = true;
                    if r.remaining() >= 4 {
                        let Ok(dx) = r.read_i16_be() else { break };
                        let Ok(dy_down) = r.read_i16_be() else { break };
                        x = x.saturating_add(i32::from(dx));
                        y = y.saturating_sub(i32::from(dy_down));
                        stitches.push(CompiledStitch::jump(tenths_to_mm(x), tenths_to_mm(y), None));
                    }
                }
                0x02 => {
                    if long_mode {
                        long_mode = false;
                    } else {
                        // End of color block stitch stream.
                        break;
                    }
                }
                0x03 => {
                    long_mode = false;
                    stitches.push(CompiledStitch::trim(tenths_to_mm(x), tenths_to_mm(y), None));
                }
                _ => {
                    long_mode = false;
                }
            }
        } else if long_mode {
            // Continuation 16-bit delta inside long mode (`b0` is high byte of dx).
            if r.remaining() < 3 {
                break;
            }
            let Ok(b1) = r.read_u8() else { break };
            let Ok(dy_down) = r.read_i16_be() else { break };
            let dx = i16::from_be_bytes([b0, b1]);
            x = x.saturating_add(i32::from(dx));
            y = y.saturating_sub(i32::from(dy_down));
            stitches.push(CompiledStitch::jump(tenths_to_mm(x), tenths_to_mm(y), None));
        } else {
            let Ok(b1) = r.read_u8() else { break };
            let dx = i32::from(b0 as i8);
            let dy_down = i32::from(b1 as i8);
            x = x.saturating_add(dx);
            y = y.saturating_sub(dy_down);
            stitches.push(CompiledStitch::normal(
                tenths_to_mm(x),
                tenths_to_mm(y),
                None,
                false,
            ));
        }
    }
}

#[inline]
fn microns_to_tenths(um: i32) -> i32 {
    if um >= 0 {
        um.saturating_add(50) / 100
    } else {
        um.saturating_sub(50) / 100
    }
}

/// Decode a `0x00 0x05 0x00` color block payload.
fn decode_vp3_color_block(
    payload: &[u8],
    center_x_um: i32,
    center_y_um: i32,
    stop_index: usize,
    palette: &mut Vec<ThreadColor>,
    stitches: &mut Vec<CompiledStitch>,
) -> TambourResult<()> {
    let mut r = ByteReader::new(payload, "vp3");
    let start_rel_x_um = r.read_i32_be()?;
    let start_rel_y_um = r.read_i32_be()?;
    let color_entries = usize::from(r.read_u8()?).max(1);
    let _transition = r.read_u8()?;

    let mut rgb = (27u8, 42u8, 74u8);
    for i in 0..color_entries {
        if r.remaining() < 5 {
            break;
        }
        let cr = r.read_u8()?;
        let cg = r.read_u8()?;
        let cb = r.read_u8()?;
        let _parts = r.read_u8()?;
        let _len = r.read_u8()?;
        if i == 0 {
            rgb = (cr, cg, cb);
        }
        if i + 1 < color_entries && r.remaining() >= 1 {
            let _ = r.read_u8();
        }
    }

    let _thread_type = r.read_u8().unwrap_or(5);
    let weight = r.read_u8().unwrap_or(40).clamp(12, 120);
    let code = r.read_u16be_ascii().unwrap_or_default();
    let name = r.read_u16be_ascii().unwrap_or_default();
    let brand_str = r.read_u16be_ascii().unwrap_or_default();

    let mut thread = ThreadColor::new(
        format!("vp3_{stop_index}"),
        brand_from_string(&brand_str),
        if code.is_empty() {
            format!("VP3-{stop_index:02}")
        } else {
            code
        },
        if name.is_empty() {
            format!("VP3 Thread {}", stop_index + 1)
        } else {
            name
        },
        rgb.0,
        rgb.1,
        rgb.2,
    );
    thread.weight = weight;
    palette.push(thread);

    // Skip shift_x, shift_y (8 bytes) + 1 byte if available, then find `0x00 0x01 0x00`.
    let _ = r.skip(9);

    let start_x_tenths = microns_to_tenths(center_x_um.saturating_add(start_rel_x_um));
    let start_y_tenths = microns_to_tenths(center_y_um.saturating_add(start_rel_y_um));

    if stop_index > 0 {
        stitches.push(CompiledStitch::color_change(
            tenths_to_mm(start_x_tenths),
            tenths_to_mm(start_y_tenths),
            stop_index,
        ));
    }

    // Locate `0x00 0x01 0x00` stitch stream inside this color block.
    if let Some(tag_pos) = find_tag(&payload[r.pos()..], TAG_STITCH_BLOCK) {
        let abs_pos = r.pos() + tag_pos;
        r.seek(abs_pos + 3)?;
        let stream_len = r.read_u32_be()? as usize;
        let avail = r.remaining().min(stream_len);
        let stream_slice = r.read_bytes(avail)?;
        decode_vp3_stitch_stream(stream_slice, start_x_tenths, start_y_tenths, stitches);
    }

    Ok(())
}

fn find_tag(haystack: &[u8], tag: [u8; 3]) -> Option<usize> {
    haystack.windows(3).position(|w| w == tag)
}

/// Decode a Husqvarna Viking / Pfaff `.VP3` binary file into a `CompiledPlan`.
/// Safely validates all big-endian block bounds with zero panics on corrupted inputs.
pub fn decode_vp3(bytes: &[u8]) -> TambourResult<CompiledPlan> {
    if bytes.len() < 16 || !bytes.starts_with(b"%vsm%") {
        return Err(format_err("vp3", "Missing %vsm% VP3 magic header"));
    }

    let mut r = ByteReader::new(bytes, "vp3");
    r.seek(6)?; // skip "%vsm%\0"
    let _prod_notes = r.read_utf16be_string()?;

    // Expect `0x00 0x02 0x00` outer file/design wrapper block.
    let tag0 = r.read_bytes(3)?;
    if tag0 != TAG_FILE_BLOCK {
        return Err(format_err(
            "vp3",
            "Expected 0x00 0x02 0x00 outer VP3 design block",
        ));
    }
    let outer_len = r.read_u32_be()? as usize;
    let outer_end = r.pos().saturating_add(outer_len).min(bytes.len());
    let outer_slice = &bytes[r.pos()..outer_end];

    let mut outer = ByteReader::new(outer_slice, "vp3");
    let _outer_notes = outer.read_utf16be_string().unwrap_or_default();
    // Skip outer bounds (16 bytes) + metadata (6 bytes) -> locate `0x00 0x03 0x00`.
    let mut title = String::from("Imported VP3");
    let mut palette: Vec<ThreadColor> = Vec::new();
    let mut stitches: Vec<CompiledStitch> = Vec::with_capacity(4096);

    let design_tag_rel = find_tag(&outer_slice[outer.pos()..], TAG_DESIGN_BLOCK)
        .ok_or_else(|| format_err("vp3", "Missing 0x00 0x03 0x00 VP3 design block"))?;
    outer.seek(outer.pos() + design_tag_rel)?;

    while outer.remaining() >= 7 && palette.len() < MAX_COLOR_STOPS {
        if outer.peek_slice(3) != Some(&TAG_DESIGN_BLOCK) {
            break;
        }
        let _ = outer.skip(3);
        let dlen = outer.read_u32_be()? as usize;
        let d_avail = outer.remaining().min(dlen);
        let d_slice = outer.read_bytes(d_avail)?;

        let mut dr = ByteReader::new(d_slice, "vp3");
        let center_x_um = dr.read_i32_be().unwrap_or(0);
        let center_y_um = dr.read_i32_be().unwrap_or(0);
        // Skip 3 zero bytes + 4 half-extents (16) + width/height (8) = 27 bytes.
        if dr.skip(27).is_ok()
            && let Ok(parsed_title) = dr.read_utf16be_string()
            && !parsed_title.is_empty()
        {
            title = parsed_title;
        }

        // Scan for `0x00 0x05 0x00` color blocks inside this `0x00 0x03 0x00` design block.
        // Anchor past `xxPP` marker when present to avoid matching inside strings/matrices.
        let mut cursor = dr.pos();
        if let Some(xxpp_rel) = d_slice[cursor..].windows(4).position(|w| w == b"xxPP") {
            let after_xxpp = cursor + xxpp_rel + 4;
            let mut pr = ByteReader::new(d_slice, "vp3");
            if pr.seek(after_xxpp + 2).is_ok() {
                let _ = pr.read_utf16be_string();
                let _ = pr.read_u16_be();
                cursor = pr.pos().min(d_slice.len());
            }
        }
        let mut found_color_block = false;
        while cursor + 7 <= d_slice.len() && palette.len() < MAX_COLOR_STOPS {
            let Some(rel) = find_tag(&d_slice[cursor..], TAG_COLOR_BLOCK) else {
                break;
            };
            let blk_start = cursor + rel;
            if blk_start + 7 > d_slice.len() {
                break;
            }
            let blk_len = u32::from_be_bytes([
                d_slice[blk_start + 3],
                d_slice[blk_start + 4],
                d_slice[blk_start + 5],
                d_slice[blk_start + 6],
            ]) as usize;
            let payload_start = blk_start + 7;
            let payload_end = payload_start.saturating_add(blk_len).min(d_slice.len());
            let stop_idx = palette.len();
            let _ = decode_vp3_color_block(
                &d_slice[payload_start..payload_end],
                center_x_um,
                center_y_um,
                stop_idx,
                &mut palette,
                &mut stitches,
            );
            found_color_block = true;
            cursor = payload_end.max(payload_start);
        }

        // Fallback: support simplified VP3 where `0x00 0x03 0x00` directly carries a `0x00 0x01 0x00` stitch stream.
        if !found_color_block && let Some(rel) = find_tag(d_slice, TAG_STITCH_BLOCK) {
            let stop_idx = palette.len();
            let _ = decode_vp3_color_block(d_slice, 0, 0, stop_idx, &mut palette, &mut stitches);
            if stitches.is_empty() && rel + 7 <= d_slice.len() {
                let slen = u32::from_be_bytes([
                    d_slice[rel + 3],
                    d_slice[rel + 4],
                    d_slice[rel + 5],
                    d_slice[rel + 6],
                ]) as usize;
                let s_end = (rel + 7).saturating_add(slen).min(d_slice.len());
                decode_vp3_stitch_stream(&d_slice[rel + 7..s_end], 0, 0, &mut stitches);
            }
        }
    }

    if let Some(last) = stitches.last().copied()
        && !matches!(last.op, StitchOp::End)
    {
        stitches.push(CompiledStitch::end(last.x, last.y));
    }

    Ok(build_compiled_plan(
        title,
        stitches,
        palette,
        None,
        FabricType::RawLinen,
    ))
}
