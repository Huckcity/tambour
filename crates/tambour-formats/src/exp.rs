//! Melco / Bernina `.EXP` headerless industrial stitch stream codec (full read & write).
//!
//! Specification implemented:
//! - Headerless byte-pair stream in 0.1 mm steps (`+X` right, `+Y` up).
//! - Signed `i8` `(dx, dy)` normal stitches clamped to `[-127, +127]` (never colliding with `0x80`).
//! - `0x80 0x01 [0x00 0x00]` color change.
//! - `0x80 0x02` normal stitch mode marker.
//! - `0x80 0x04 dx dy` jump (auto-split >12.7 mm).
//! - `0x80 0x80` stop/end (and `0x80 0x80 0x07 0x00` mid-stream trim).

use tambour_model::{
    CompiledPlan, CompiledStitch, FabricType, StitchOp, TambourResult, ThreadColor,
};

use crate::common::{
    ByteReader, MAX_DECODED_STITCHES, build_compiled_plan, format_err, mm_to_tenths, split_delta,
    tenths_to_mm,
};

/// Maximum signed displacement per EXP stitch or jump record (`±12.7 mm`).
const EXP_MAX_DELTA: i32 = 127;

/// Encode a `CompiledPlan` into a Melco / Bernina `.EXP` binary stitch stream.
pub fn encode_exp(plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(plan.stitches.len() * 2 + 16);

    let mut cur_x: i32 = 0;
    let mut cur_y: i32 = 0;
    let mut has_stitched = false;

    for st in &plan.stitches {
        let tx = mm_to_tenths(st.x);
        let ty = mm_to_tenths(st.y);

        match st.op {
            StitchOp::Normal => {
                let dx = tx - cur_x;
                let dy = ty - cur_y;
                if !has_stitched {
                    if dx != 0 || dy != 0 {
                        for (sx, sy) in split_delta(dx, dy, EXP_MAX_DELTA) {
                            out.extend_from_slice(&[
                                0x80,
                                0x04,
                                (sx as i8) as u8,
                                (sy as i8) as u8,
                            ]);
                            cur_x += sx;
                            cur_y += sy;
                        }
                    }
                    out.extend_from_slice(&[0x00, 0x00]);
                    has_stitched = true;
                } else if dx.abs() <= EXP_MAX_DELTA && dy.abs() <= EXP_MAX_DELTA {
                    out.push((dx as i8) as u8);
                    out.push((dy as i8) as u8);
                    cur_x += dx;
                    cur_y += dy;
                } else {
                    let steps = split_delta(dx, dy, EXP_MAX_DELTA);
                    let last = steps.len().saturating_sub(1);
                    for (i, (sx, sy)) in steps.into_iter().enumerate() {
                        if i == last {
                            out.push((sx as i8) as u8);
                            out.push((sy as i8) as u8);
                        } else {
                            out.extend_from_slice(&[
                                0x80,
                                0x04,
                                (sx as i8) as u8,
                                (sy as i8) as u8,
                            ]);
                        }
                        cur_x += sx;
                        cur_y += sy;
                    }
                }
            }
            StitchOp::Jump => {
                let dx = tx - cur_x;
                let dy = ty - cur_y;
                if dx != 0 || dy != 0 {
                    for (sx, sy) in split_delta(dx, dy, EXP_MAX_DELTA) {
                        out.extend_from_slice(&[0x80, 0x04, (sx as i8) as u8, (sy as i8) as u8]);
                        cur_x += sx;
                        cur_y += sy;
                    }
                }
            }
            StitchOp::Trim => {
                let dx = tx - cur_x;
                let dy = ty - cur_y;
                if dx != 0 || dy != 0 {
                    for (sx, sy) in split_delta(dx, dy, EXP_MAX_DELTA) {
                        out.extend_from_slice(&[0x80, 0x04, (sx as i8) as u8, (sy as i8) as u8]);
                        cur_x += sx;
                        cur_y += sy;
                    }
                }
                // Melco trim command sequence.
                out.extend_from_slice(&[0x80, 0x80, 0x07, 0x00]);
            }
            StitchOp::ColorChange { .. } => {
                if has_stitched {
                    out.extend_from_slice(&[0x80, 0x01, 0x00, 0x00]);
                }
            }
            StitchOp::Stop => {
                if has_stitched {
                    out.extend_from_slice(&[0x80, 0x01, 0x00, 0x00]);
                }
            }
            StitchOp::End => break,
        }
    }

    // End of EXP stream.
    out.extend_from_slice(&[0x80, 0x80]);
    Ok(out)
}

/// Decode a Melco / Bernina `.EXP` binary stream into a `CompiledPlan`.
/// Safely handles odd-length, truncated, or hostile byte streams with zero panics.
pub fn decode_exp(bytes: &[u8]) -> TambourResult<CompiledPlan> {
    if bytes.is_empty() {
        return Err(format_err("exp", "Empty EXP file"));
    }

    let mut r = ByteReader::new(bytes, "exp");
    let mut stitches: Vec<CompiledStitch> = Vec::with_capacity((bytes.len() / 2).min(65_536));
    let mut x_tenths: i32 = 0;
    let mut y_tenths: i32 = 0;
    let mut thread_index: usize = 0;

    while r.remaining() >= 2 && stitches.len() < MAX_DECODED_STITCHES {
        let b0 = r.read_u8()?;
        let b1 = r.read_u8()?;

        if b0 == 0x80 {
            match b1 {
                0x01 => {
                    // Color change (consume canonical Melco trailing `0x00 0x00` if present).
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
                0x02 => {
                    // Normal stitch marker (next pair is interpreted normally).
                }
                0x04 => {
                    if r.remaining() < 2 {
                        break;
                    }
                    let dx = i32::from(r.read_i8()?);
                    let dy = i32::from(r.read_i8()?);
                    x_tenths = x_tenths.saturating_add(dx);
                    y_tenths = y_tenths.saturating_add(dy);
                    stitches.push(CompiledStitch::jump(
                        tenths_to_mm(x_tenths),
                        tenths_to_mm(y_tenths),
                        None,
                    ));
                }
                0x80 => {
                    // Mid-stream Melco trim (`0x80 0x80 0x07 0x00`) vs stop/end.
                    if let Some(next) = r.peek_slice(2)
                        && next == [0x07, 0x00]
                    {
                        let _ = r.skip(2);
                        stitches.push(CompiledStitch::trim(
                            tenths_to_mm(x_tenths),
                            tenths_to_mm(y_tenths),
                            None,
                        ));
                    } else if r.remaining() == 0 {
                        stitches.push(CompiledStitch::end(
                            tenths_to_mm(x_tenths),
                            tenths_to_mm(y_tenths),
                        ));
                        break;
                    } else if let Some(next) = r.peek_slice(2)
                        && next == [0x00, 0x00]
                    {
                        let _ = r.skip(2);
                        stitches.push(CompiledStitch::trim(
                            tenths_to_mm(x_tenths),
                            tenths_to_mm(y_tenths),
                            None,
                        ));
                    } else {
                        stitches.push(CompiledStitch::end(
                            tenths_to_mm(x_tenths),
                            tenths_to_mm(y_tenths),
                        ));
                        break;
                    }
                }
                _ => {
                    // Unknown extended command; safely ignore.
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

    let palette = ThreadColor::default_palette();
    Ok(build_compiled_plan(
        "Imported EXP",
        stitches,
        palette,
        None,
        FabricType::RawLinen,
    ))
}
