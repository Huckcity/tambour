//! Tajima `.DST` industrial binary machine embroidery codec (full read & write).
//!
//! Specification implemented:
//! - Exact 512-byte ASCII header (`LA`, `ST`, `CO`, `+X`, `-X`, `+Y`, `-Y`, `AX`, `AY`, `MX`, `MY`, `PD`, `0x1A`).
//! - Exact Tajima balanced-ternary 3-byte stitch records (`±1, ±3, ±9, ±27, ±81` in 0.1 mm, max `±12.1 mm`).
//! - Automatic balanced splitting of jumps and long moves exceeding `±12.1 mm`.
//! - Control flags (`0x03` normal, `0x83` jump, `0xC3` color change/stop, `0x00 0x00 0xF3` EOF).
//! - Trim encoding/decoding using the Tajima 3-consecutive-jumps convention.

use tambour_model::{
    CompiledPlan, CompiledStitch, FabricType, StitchOp, TambourResult, ThreadColor,
};

use crate::common::{
    MAX_DECODED_STITCHES, build_compiled_plan, format_err, latin1_trimmed, mm_to_tenths,
    sanitize_ascii_label, split_delta, tenths_to_mm,
};

/// Exact byte length of the Tajima `.DST` ASCII header.
pub const DST_HEADER_LEN: usize = 512;

/// Maximum single-record displacement in 0.1 mm units (`1 + 3 + 9 + 27 + 81 = 121`).
pub const DST_MAX_DELTA: i32 = 121;

/// Flag bits in byte 2 of a 3-byte Tajima DST record.
const FLAG_NORMAL: u8 = 0x03;
const FLAG_JUMP: u8 = 0x83;
const FLAG_COLOR_CHANGE: u8 = 0xC3;
const FLAG_EOF: [u8; 3] = [0x00, 0x00, 0xF3];

/// Decompose an integer in `[-121, +121]` into 5 balanced-ternary trits `(d0, d1, d2, d3, d4)`
/// for weights `(1, 3, 9, 27, 81)` where each trit is in `{-1, 0, +1}`.
#[inline]
fn to_balanced_ternary(value: i32) -> (i8, i8, i8, i8, i8) {
    let mut v = value.clamp(-DST_MAX_DELTA, DST_MAX_DELTA);
    let d4 = if v > 40 {
        v -= 81;
        1
    } else if v < -40 {
        v += 81;
        -1
    } else {
        0
    };
    let d3 = if v > 13 {
        v -= 27;
        1
    } else if v < -13 {
        v += 27;
        -1
    } else {
        0
    };
    let d2 = if v > 4 {
        v -= 9;
        1
    } else if v < -4 {
        v += 9;
        -1
    } else {
        0
    };
    let d1 = if v > 1 {
        v -= 3;
        1
    } else if v < -1 {
        v += 3;
        -1
    } else {
        0
    };
    let d0 = v as i8;
    (d0, d1, d2, d3, d4)
}

/// Encode a single Tajima DST 3-byte record with `(dx, dy)` in `[-121, +121]` tenths of mm.
/// Coordinate convention: `+X` right, `+Y` up (identical to Tambour).
pub fn encode_dst_record(dx: i32, dy: i32, control_flag: u8) -> [u8; 3] {
    let (x1, x3, x9, x27, x81) = to_balanced_ternary(dx);
    let (y1, y3, y9, y27, y81) = to_balanced_ternary(dy);

    let mut b0: u8 = 0;
    let mut b1: u8 = 0;
    let mut b2: u8 = control_flag;

    // X bits
    match x1 {
        1 => b0 |= 0x01,
        -1 => b0 |= 0x02,
        _ => {}
    }
    match x9 {
        1 => b0 |= 0x04,
        -1 => b0 |= 0x08,
        _ => {}
    }
    match x3 {
        1 => b1 |= 0x01,
        -1 => b1 |= 0x02,
        _ => {}
    }
    match x27 {
        1 => b1 |= 0x04,
        -1 => b1 |= 0x08,
        _ => {}
    }
    match x81 {
        1 => b2 |= 0x04,
        -1 => b2 |= 0x08,
        _ => {}
    }

    // Y bits (+Y up in Tajima DST)
    match y1 {
        1 => b0 |= 0x80,
        -1 => b0 |= 0x40,
        _ => {}
    }
    match y9 {
        1 => b0 |= 0x20,
        -1 => b0 |= 0x10,
        _ => {}
    }
    match y3 {
        1 => b1 |= 0x80,
        -1 => b1 |= 0x40,
        _ => {}
    }
    match y27 {
        1 => b1 |= 0x20,
        -1 => b1 |= 0x10,
        _ => {}
    }
    match y81 {
        1 => b2 |= 0x20,
        -1 => b2 |= 0x10,
        _ => {}
    }

    [b0, b1, b2]
}

/// Decoded interpretation of a 3-byte Tajima DST record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DstRecordKind {
    Normal,
    Jump,
    ColorChange,
    SequinMode,
    Eof,
}

/// Decode a single 3-byte Tajima DST record into `(dx_tenths, dy_tenths, kind)`.
pub fn decode_dst_record(rec: [u8; 3]) -> (i32, i32, DstRecordKind) {
    let [b0, b1, b2] = rec;

    if b0 == 0x00 && b1 == 0x00 && b2 == 0xF3 {
        return (0, 0, DstRecordKind::Eof);
    }

    let mut dx: i32 = 0;
    let mut dy: i32 = 0;

    if (b0 & 0x01) != 0 {
        dx += 1;
    }
    if (b0 & 0x02) != 0 {
        dx -= 1;
    }
    if (b0 & 0x04) != 0 {
        dx += 9;
    }
    if (b0 & 0x08) != 0 {
        dx -= 9;
    }
    if (b0 & 0x80) != 0 {
        dy += 1;
    }
    if (b0 & 0x40) != 0 {
        dy -= 1;
    }
    if (b0 & 0x20) != 0 {
        dy += 9;
    }
    if (b0 & 0x10) != 0 {
        dy -= 9;
    }

    if (b1 & 0x01) != 0 {
        dx += 3;
    }
    if (b1 & 0x02) != 0 {
        dx -= 3;
    }
    if (b1 & 0x04) != 0 {
        dx += 27;
    }
    if (b1 & 0x08) != 0 {
        dx -= 27;
    }
    if (b1 & 0x80) != 0 {
        dy += 3;
    }
    if (b1 & 0x40) != 0 {
        dy -= 3;
    }
    if (b1 & 0x20) != 0 {
        dy += 27;
    }
    if (b1 & 0x10) != 0 {
        dy -= 27;
    }

    if (b2 & 0x04) != 0 {
        dx += 81;
    }
    if (b2 & 0x08) != 0 {
        dx -= 81;
    }
    if (b2 & 0x20) != 0 {
        dy += 81;
    }
    if (b2 & 0x10) != 0 {
        dy -= 81;
    }

    let kind = if (b2 & 0xF3) == 0xF3 && dx == 0 && dy == 0 {
        DstRecordKind::Eof
    } else if (b2 & 0xC3) == 0xC3 {
        DstRecordKind::ColorChange
    } else if (b2 & 0x83) == 0x83 {
        DstRecordKind::Jump
    } else if (b2 & 0x43) == 0x43 {
        DstRecordKind::SequinMode
    } else {
        DstRecordKind::Normal
    };

    (dx, dy, kind)
}

/// Encode a `CompiledPlan` into a spec-compliant Tajima `.DST` binary buffer.
pub fn encode_dst(plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
    let mut records: Vec<[u8; 3]> = Vec::with_capacity(plan.stitches.len() + 16);

    let mut cur_x: i32 = 0;
    let mut cur_y: i32 = 0;
    let mut min_x: i32 = 0;
    let mut max_x: i32 = 0;
    let mut min_y: i32 = 0;
    let mut max_y: i32 = 0;
    let mut has_bounds = false;
    let mut color_changes: usize = 0;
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

    for st in &plan.stitches {
        let tx = mm_to_tenths(st.x);
        let ty = mm_to_tenths(st.y);

        match st.op {
            StitchOp::Normal => {
                let dx = tx - cur_x;
                let dy = ty - cur_y;
                if !has_stitched {
                    // Position needle over first stitch without sewing from (0,0).
                    if dx != 0 || dy != 0 {
                        for (sx, sy) in split_delta(dx, dy, DST_MAX_DELTA) {
                            records.push(encode_dst_record(sx, sy, FLAG_JUMP));
                            cur_x += sx;
                            cur_y += sy;
                        }
                    }
                    records.push(encode_dst_record(0, 0, FLAG_NORMAL));
                    update_bounds(cur_x, cur_y);
                    has_stitched = true;
                } else if dx.abs() <= DST_MAX_DELTA && dy.abs() <= DST_MAX_DELTA {
                    records.push(encode_dst_record(dx, dy, FLAG_NORMAL));
                    cur_x += dx;
                    cur_y += dy;
                    update_bounds(cur_x, cur_y);
                } else {
                    // Long normal stitch (> 12.1 mm): split travel into jump steps + landing stitch.
                    let steps = split_delta(dx, dy, DST_MAX_DELTA);
                    let last_idx = steps.len().saturating_sub(1);
                    for (i, (sx, sy)) in steps.into_iter().enumerate() {
                        let flag = if i == last_idx {
                            FLAG_NORMAL
                        } else {
                            FLAG_JUMP
                        };
                        records.push(encode_dst_record(sx, sy, flag));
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
                    for (sx, sy) in split_delta(dx, dy, DST_MAX_DELTA) {
                        records.push(encode_dst_record(sx, sy, FLAG_JUMP));
                        cur_x += sx;
                        cur_y += sy;
                    }
                }
            }
            StitchOp::Trim => {
                // Move to trim coordinate if needed, then emit 3 zero-length jumps (Tajima trim).
                let dx = tx - cur_x;
                let dy = ty - cur_y;
                if dx != 0 || dy != 0 {
                    for (sx, sy) in split_delta(dx, dy, DST_MAX_DELTA) {
                        records.push(encode_dst_record(sx, sy, FLAG_JUMP));
                        cur_x += sx;
                        cur_y += sy;
                    }
                }
                records.push(encode_dst_record(0, 0, FLAG_JUMP));
                records.push(encode_dst_record(0, 0, FLAG_JUMP));
                records.push(encode_dst_record(0, 0, FLAG_JUMP));
            }
            StitchOp::ColorChange { .. } => {
                if has_stitched {
                    records.push(encode_dst_record(0, 0, FLAG_COLOR_CHANGE));
                    color_changes += 1;
                }
            }
            StitchOp::Stop => {
                if has_stitched {
                    records.push(encode_dst_record(0, 0, FLAG_COLOR_CHANGE));
                }
            }
            StitchOp::End => break,
        }
    }

    let stitch_record_count = records.len();
    records.push(FLAG_EOF);

    // Format 512-byte ASCII header.
    let label = sanitize_ascii_label(&plan.title, 16);
    let pos_x = max_x.clamp(0, 99_999);
    let neg_x = (-min_x).clamp(0, 99_999);
    let pos_y = max_y.clamp(0, 99_999);
    let neg_y = (-min_y).clamp(0, 99_999);
    let ax_sign = if cur_x < 0 { '-' } else { '+' };
    let ay_sign = if cur_y < 0 { '-' } else { '+' };
    let ax_val = cur_x.abs().min(99_999);
    let ay_val = cur_y.abs().min(99_999);

    let header_str = format!(
        "LA:{label:<16}\r\
         ST:{st:>7}\r\
         CO:{co:>3}\r\
         +X:{pos_x:>5}\r\
         -X:{neg_x:>5}\r\
         +Y:{pos_y:>5}\r\
         -Y:{neg_y:>5}\r\
         AX:{ax_sign}{ax_val:>5}\r\
         AY:{ay_sign}{ay_val:>5}\r\
         MX:+    0\r\
         MY:+    0\r\
         PD:******\r",
        st = stitch_record_count.min(9_999_999),
        co = color_changes.min(999),
    );

    let mut out = Vec::with_capacity(DST_HEADER_LEN + records.len() * 3);
    let mut header = [b' '; DST_HEADER_LEN];
    let hb = header_str.as_bytes();
    let copy_len = hb.len().min(DST_HEADER_LEN - 1);
    header[..copy_len].copy_from_slice(&hb[..copy_len]);
    header[copy_len] = 0x1A;
    out.extend_from_slice(&header);

    for rec in records {
        out.extend_from_slice(&rec);
    }
    Ok(out)
}

/// Parse metadata fields from the 512-byte Tajima DST header.
fn parse_dst_header_label(header: &[u8]) -> String {
    // Stop at 0x1A if present.
    let end = header
        .iter()
        .position(|&b| b == 0x1A)
        .unwrap_or(header.len());
    let text = latin1_trimmed(&header[..end]);
    for segment in text.split(['\r', '\n']) {
        let seg = segment.trim();
        if let Some(rest) = seg.strip_prefix("LA:") {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    "Imported DST".to_string()
}

/// Decode a Tajima `.DST` binary file into a `CompiledPlan`.
/// Safely handles truncated, malformed, or hostile inputs with zero panics.
pub fn decode_dst(bytes: &[u8]) -> TambourResult<CompiledPlan> {
    if bytes.len() < DST_HEADER_LEN {
        return Err(format_err(
            "dst",
            format!(
                "File too short for Tajima DST header ({} bytes, need at least {DST_HEADER_LEN})",
                bytes.len()
            ),
        ));
    }

    let title = parse_dst_header_label(&bytes[..DST_HEADER_LEN]);
    let body = &bytes[DST_HEADER_LEN..];

    let mut stitches: Vec<CompiledStitch> = Vec::with_capacity((body.len() / 3).min(65_536));
    let mut x_tenths: i32 = 0;
    let mut y_tenths: i32 = 0;
    let mut thread_index: usize = 0;
    let mut consecutive_jumps: usize = 0;
    let mut consecutive_zero_jumps: usize = 0;
    let mut saw_normal = false;

    for &rec in body.as_chunks::<3>().0 {
        if stitches.len() >= MAX_DECODED_STITCHES {
            break;
        }
        let (dx, dy, kind) = decode_dst_record(rec);

        match kind {
            DstRecordKind::Eof => {
                if consecutive_zero_jumps >= 3 {
                    stitches.push(CompiledStitch::trim(
                        tenths_to_mm(x_tenths),
                        tenths_to_mm(y_tenths),
                        None,
                    ));
                }
                stitches.push(CompiledStitch::end(
                    tenths_to_mm(x_tenths),
                    tenths_to_mm(y_tenths),
                ));
                break;
            }
            DstRecordKind::ColorChange => {
                if consecutive_zero_jumps >= 3 {
                    stitches.push(CompiledStitch::trim(
                        tenths_to_mm(x_tenths),
                        tenths_to_mm(y_tenths),
                        None,
                    ));
                }
                consecutive_jumps = 0;
                consecutive_zero_jumps = 0;
                x_tenths = x_tenths.saturating_add(dx);
                y_tenths = y_tenths.saturating_add(dy);
                thread_index = thread_index.saturating_add(1);
                stitches.push(CompiledStitch::color_change(
                    tenths_to_mm(x_tenths),
                    tenths_to_mm(y_tenths),
                    thread_index,
                ));
            }
            DstRecordKind::Jump => {
                x_tenths = x_tenths.saturating_add(dx);
                y_tenths = y_tenths.saturating_add(dy);
                consecutive_jumps += 1;
                if dx == 0 && dy == 0 {
                    consecutive_zero_jumps += 1;
                    if consecutive_zero_jumps == 3 {
                        stitches.push(CompiledStitch::trim(
                            tenths_to_mm(x_tenths),
                            tenths_to_mm(y_tenths),
                            None,
                        ));
                    }
                } else {
                    if consecutive_zero_jumps >= 3 {
                        // Already emitted trim for prior zero jumps.
                    }
                    consecutive_zero_jumps = 0;
                    stitches.push(CompiledStitch::jump(
                        tenths_to_mm(x_tenths),
                        tenths_to_mm(y_tenths),
                        None,
                    ));
                }
            }
            DstRecordKind::SequinMode => {
                x_tenths = x_tenths.saturating_add(dx);
                y_tenths = y_tenths.saturating_add(dy);
            }
            DstRecordKind::Normal => {
                // Standard Tajima trim heuristic: 3+ consecutive travel jumps between stitch blocks
                // triggers a machine trim before resuming sewing.
                if saw_normal && consecutive_jumps >= 3 && consecutive_zero_jumps < 3 {
                    stitches.push(CompiledStitch::trim(
                        tenths_to_mm(x_tenths),
                        tenths_to_mm(y_tenths),
                        None,
                    ));
                }
                consecutive_jumps = 0;
                consecutive_zero_jumps = 0;
                x_tenths = x_tenths.saturating_add(dx);
                y_tenths = y_tenths.saturating_add(dy);
                saw_normal = true;
                stitches.push(CompiledStitch::normal(
                    tenths_to_mm(x_tenths),
                    tenths_to_mm(y_tenths),
                    None,
                    false,
                ));
            }
        }
    }

    // DST carries no color RGB metadata; assign distinct default palette threads per stop.
    let palette = ThreadColor::default_palette();
    Ok(build_compiled_plan(
        title,
        stitches,
        palette,
        None,
        FabricType::RawLinen,
    ))
}
