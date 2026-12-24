//! Photorealistic software 3D physical thread PNG renderer.
//!
//! Renders a `CompiledPlan` as real stitched 40wt 3-ply rayon/cotton embroidery on procedural
//! woven fabric stretched inside a beechwood tambour hoop with a brass tension screw:
//! - Procedural woven fabric textures for all 8 `FabricType` presets (raw linen, indigo denim twill,
//!   wool felt, black pique knit, duck canvas, midnight velvet, patch twill, terry towel).
//! - Realistic beechwood inner + outer hoop rings with woodgrain, bevel lighting, cast shadows,
//!   and top brass tension hardware.
//! - Every stitch segment rendered with needle-hole dimples, soft contact drop shadows, tapered
//!   needle-dip ends, cylindrical normal shading, Kajiya-Kay directional anisotropic satin sheen,
//!   anti-aliased 3-ply spiral twist micro-relief, and recessed underlay depth.

use std::f32::consts::TAU;

use tambour_model::{
    BBox, CompiledPlan, FabricType, HoopShape, StitchOp, TambourError, TambourResult, ThreadColor,
};

use crate::common::split_plan_into_color_blocks;
use crate::palettes::parse_hex_rgb;

/// Fast deterministic 2D integer hash returning a value in `[0.0, 1.0]`.
#[inline]
fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 * (1.0 / 16_777_215.0)
}

/// Smooth bilinear value noise in `[0.0, 1.0]`.
#[inline]
fn value_noise(x: f32, y: f32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash2(ix, iy);
    let b = hash2(ix + 1, iy);
    let c = hash2(ix, iy + 1);
    let d = hash2(ix + 1, iy + 1);
    (a + (b - a) * ux) + ((c + (d - c) * ux) - (a + (b - a) * ux)) * uy
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let denom = edge1 - edge0;
    if denom.abs() < 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / denom).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn rgb_u8_to_f32(rgb: (u8, u8, u8)) -> [f32; 3] {
    [
        f32::from(rgb.0) / 255.0,
        f32::from(rgb.1) / 255.0,
        f32::from(rgb.2) / 255.0,
    ]
}

#[inline]
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Signed distance in millimeters from the inner sewing boundary of `plan.hoop`.
/// Negative inside the stretched fabric, positive on the wooden hoop rings and studio table.
#[inline]
fn hoop_sdf_mm(x: f32, y: f32, hw: f32, hh: f32, cr: f32, shape: HoopShape) -> f32 {
    match shape {
        HoopShape::Round => {
            let r = hw.min(hh);
            (x * x + y * y).sqrt() - r
        }
        HoopShape::Oval => {
            let rx = hw.max(1.0);
            let ry = hh.max(1.0);
            let nx = x / rx;
            let ny = y / ry;
            let len = (nx * nx + ny * ny).sqrt();
            (len - 1.0) * rx.min(ry)
        }
        HoopShape::Rectangle => {
            let qx = x.abs() - hw;
            let qy = y.abs() - hh;
            let out_d = qx.max(0.0).hypot(qy.max(0.0));
            let in_d = qx.max(qy).min(0.0);
            out_d + in_d
        }
        HoopShape::RoundedRect => {
            let r = cr.clamp(0.0, hw.min(hh));
            let qx = x.abs() - (hw - r);
            let qy = y.abs() - (hh - r);
            let out_d = qx.max(0.0).hypot(qy.max(0.0));
            let in_d = qx.max(qy).min(0.0);
            out_d + in_d - r
        }
    }
}

/// Sample procedural woven fabric RGB at physical millimeter coordinates `(x_mm, y_mm)`.
#[inline]
fn sample_fabric(
    fabric: FabricType,
    bg: [f32; 3],
    weave: [f32; 3],
    x_mm: f32,
    y_mm: f32,
    detail_fade: f32,
) -> [f32; 3] {
    let grain = match fabric {
        FabricType::RawLinen => {
            let pitch = 1.65; // threads per mm
            let wx = (x_mm * pitch * TAU).sin();
            let wy = (y_mm * pitch * TAU).sin();
            let ix = (x_mm * pitch).floor() as i32;
            let iy = (y_mm * pitch).floor() as i32;
            let checker = if ((ix + iy) & 1) == 0 { 1.0 } else { -1.0 };
            let slub_h = (hash2(0, iy) - 0.5) * 0.28;
            let slub_v = (hash2(ix, 0) - 0.5) * 0.28;
            let over_under = (wx * 0.5 + wy * 0.5) * 0.35 + checker * (wx - wy) * 0.22;
            (0.5 + over_under + slub_h + slub_v).clamp(0.0, 1.0)
        }
        FabricType::IndigoDenim => {
            // Classic 2/1 diagonal denim twill with subtle pale weft flecks.
            let diag = (x_mm * 2.4 + y_mm * 2.4).rem_euclid(1.0);
            let twill = if diag < 0.65 { 0.25 } else { 0.82 };
            let cross = ((x_mm * 2.2 - y_mm * 2.2) * TAU).sin() * 0.12;
            let fleck = if hash2((x_mm * 3.0) as i32, (y_mm * 3.0) as i32) > 0.93 {
                0.35
            } else {
                0.0
            };
            (twill + cross + fleck).clamp(0.0, 1.0)
        }
        FabricType::CreamFelt => {
            let n1 = value_noise(x_mm * 1.4, y_mm * 1.4);
            let n2 = value_noise(x_mm * 4.5 + 17.3, y_mm * 4.5 - 9.1);
            let speck = (hash2((x_mm * 6.0) as i32, (y_mm * 6.0) as i32) - 0.5) * 0.18;
            (0.30 + n1 * 0.42 + n2 * 0.28 + speck).clamp(0.0, 1.0)
        }
        FabricType::BlackPique => {
            // Honeycomb polo knit dimples.
            let u = (x_mm * 1.5).rem_euclid(1.0) - 0.5;
            let row = (y_mm * 1.5).floor() as i32;
            let u_shift = if (row & 1) != 0 {
                ((x_mm * 1.5 + 0.5).rem_euclid(1.0)) - 0.5
            } else {
                u
            };
            let v = (y_mm * 1.5).rem_euclid(1.0) - 0.5;
            let diamond = (u_shift.abs() + v.abs()) * 1.55;
            (1.0 - diamond).clamp(0.0, 1.0)
        }
        FabricType::DuckCanvas => {
            // Sturdy 2×2 basket weave.
            let bx = (x_mm * 1.4 * TAU).sin();
            let by = (y_mm * 1.4 * TAU).sin();
            let ix = (x_mm * 0.7).floor() as i32;
            let iy = (y_mm * 0.7).floor() as i32;
            let block = if ((ix + iy) & 1) == 0 { bx } else { by };
            let noise = (hash2((x_mm * 2.8) as i32, (y_mm * 2.8) as i32) - 0.5) * 0.15;
            (0.5 + block * 0.38 + noise).clamp(0.0, 1.0)
        }
        FabricType::DarkVelvet => {
            // Plush directional nap sheen with micro-grain.
            let nap = value_noise(x_mm * 0.12, y_mm * 0.12);
            let micro = hash2((x_mm * 5.0) as i32, (y_mm * 5.0) as i32) * 0.16;
            (nap * 0.75 + micro).clamp(0.0, 1.0)
        }
        FabricType::CottonTwill => {
            let rib = ((x_mm * 2.8 + y_mm * 2.8) * TAU).sin() * 0.36;
            let cross = ((x_mm * 2.8 - y_mm * 2.8) * TAU).sin() * 0.10;
            (0.5 + rib + cross).clamp(0.0, 1.0)
        }
        FabricType::TerryTowel => {
            let loop1 = value_noise(x_mm * 2.2, y_mm * 2.2);
            let loop2 = value_noise(x_mm * 5.2 + 3.1, y_mm * 5.2 - 5.4);
            let shadow = if loop1 < 0.32 { -0.25 } else { 0.18 };
            (0.42 + loop1 * 0.32 + loop2 * 0.24 + shadow).clamp(0.0, 1.0)
        }
    };

    let blend = (grain * 0.78 * detail_fade).clamp(0.0, 0.85);
    mix3(bg, weave, blend)
}

/// Sample warm bent-beechwood grain for the embroidery hoop rings.
#[inline]
fn sample_beechwood(x_mm: f32, y_mm: f32, sdf_mm: f32, ring_t: f32, is_outer: bool) -> [f32; 3] {
    // Smooth laminated bent-wood veneer rings following the hoop contour (works cleanly on round & rect hoops).
    let n_low = value_noise(x_mm * 0.08 + 11.3, y_mm * 0.08 - 7.1);
    let n_fine = value_noise(x_mm * 0.38 - 4.2, y_mm * 0.38 + 9.7);
    let veneer = ((sdf_mm * 1.85 + n_low * 3.4).sin() * 0.5 + 0.5) * 0.58 + n_fine * 0.42;

    let light_wood = if is_outer {
        [0.86, 0.72, 0.52]
    } else {
        [0.82, 0.67, 0.47]
    };
    let dark_wood = if is_outer {
        [0.65, 0.48, 0.30]
    } else {
        [0.60, 0.44, 0.27]
    };
    let base = mix3(dark_wood, light_wood, veneer);

    // Cylindrical bevel across ring cross-section `ring_t ∈ [0, 1]` using smooth outward direction.
    let dist = (x_mm * x_mm + y_mm * y_mm).sqrt().max(1e-3);
    let out_x = x_mm / dist;
    let out_y = -y_mm / dist; // screen-Y-down
    let u = ring_t * 2.0 - 1.0;
    let nz = (1.0 - u * u).max(0.0).sqrt();
    let nx = out_x * u;
    let ny = out_y * u;
    let ndotl = (nx * -0.52 + ny * -0.60 + nz * 0.61).max(0.0);
    let spec = (nx * -0.30 + ny * -0.35 + nz * 0.89).max(0.0).powf(18.0) * 0.14;
    let shade = 0.56 + 0.54 * ndotl;
    [
        (base[0] * shade + spec).clamp(0.0, 1.0),
        (base[1] * shade + spec).clamp(0.0, 1.0),
        (base[2] * shade + spec).clamp(0.0, 1.0),
    ]
}

struct RenderSegment {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    rgb: [f32; 3],
    sheen: f32,
    weight: u8,
    is_underlay: bool,
}

#[inline]
fn blend_over(buf: &mut [f32], idx: usize, src: [f32; 3], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    buf[idx] = buf[idx] * inv + src[0] * a;
    buf[idx + 1] = buf[idx + 1] * inv + src[1] * a;
    buf[idx + 2] = buf[idx + 2] * inv + src[2] * a;
}

#[inline]
fn darken_over(buf: &mut [f32], idx: usize, factor: f32) {
    let f = factor.clamp(0.0, 1.0);
    buf[idx] *= f;
    buf[idx + 1] *= f;
    buf[idx + 2] *= f;
}

/// Draw a tiny fabric needle-hole micro-dimple at pixel coordinate `(cx, cy)`.
fn draw_needle_dimple(
    buf: &mut [f32],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    radius: f32,
    strength: f32,
) {
    let r = radius.clamp(0.6, 5.0);
    let x0 = (cx - r - 0.5).floor().max(0.0) as usize;
    let x1 = ((cx + r + 0.5).ceil() as usize).min(w.saturating_sub(1));
    let y0 = (cy - r - 0.5).floor().max(0.0) as usize;
    let y1 = ((cy + r + 0.5).ceil() as usize).min(h.saturating_sub(1));
    let inv_r2 = 1.0 / (r * r).max(0.25);

    for py in y0..=y1 {
        let dy = py as f32 + 0.5 - cy;
        let row_off = py * w;
        for px in x0..=x1 {
            let dx = px as f32 + 0.5 - cx;
            let d2 = (dx * dx + dy * dy) * inv_r2;
            if d2 < 1.0 {
                let falloff = (1.0 - d2) * (1.0 - d2);
                let idx = (row_off + px) * 3;
                darken_over(buf, idx, 1.0 - strength * falloff);
            }
        }
    }
}

/// Render a single 3D physical 3-ply twisted thread segment with contact shadow and anisotropic satin sheen.
fn draw_thread_segment(buf: &mut [f32], w: usize, h: usize, seg: &RenderSegment, px_per_mm: f32) {
    let dx = seg.x1 - seg.x0;
    let dy = seg.y1 - seg.y0;
    let len_px = dx.hypot(dy);
    if len_px < 0.15 {
        return;
    }

    // Physical 40wt rayon thread width ≈ 0.46 mm (radius 0.23 mm), slightly thinner for underlay.
    let weight_scale = (40.0 / f32::from(seg.weight.max(20))).sqrt();
    let base_r_mm = 0.235 * weight_scale * if seg.is_underlay { 0.80 } else { 1.0 };
    let r_px = (base_r_mm * px_per_mm).clamp(0.85, 16.0);

    let tx = dx / len_px;
    let ty = dy / len_px;
    let nx2 = -ty;
    let ny2 = tx;

    // 1. Needle-hole micro-dimples at stitch penetration points.
    if !seg.is_underlay && r_px >= 1.1 {
        draw_needle_dimple(buf, w, h, seg.x0, seg.y0, r_px * 0.58, 0.22);
        draw_needle_dimple(buf, w, h, seg.x1, seg.y1, r_px * 0.58, 0.22);
    }

    // 2. Soft contact drop shadow cast onto fabric & lower threads.
    let sh_ox = 0.38 * r_px + 0.25;
    let sh_oy = 0.58 * r_px + 0.35;
    let sh_r = r_px * 1.16 + 0.45;
    let sh_strength = if seg.is_underlay { 0.16 } else { 0.30 };
    {
        let min_x = (seg.x0.min(seg.x1) + sh_ox - sh_r - 1.0).floor().max(0.0) as usize;
        let max_x =
            ((seg.x0.max(seg.x1) + sh_ox + sh_r + 1.0).ceil() as usize).min(w.saturating_sub(1));
        let min_y = (seg.y0.min(seg.y1) + sh_oy - sh_r - 1.0).floor().max(0.0) as usize;
        let max_y =
            ((seg.y0.max(seg.y1) + sh_oy + sh_r + 1.0).ceil() as usize).min(h.saturating_sub(1));
        let sx0 = seg.x0 + sh_ox;
        let sy0 = seg.y0 + sh_oy;
        let inv_sh_r = 1.0 / sh_r.max(0.5);

        for py in min_y..=max_y {
            let ry = py as f32 + 0.5 - sy0;
            let row_off = py * w;
            for px in min_x..=max_x {
                let rx = px as f32 + 0.5 - sx0;
                let along = (rx * tx + ry * ty).clamp(0.0, len_px);
                let cx = rx - tx * along;
                let cy = ry - ty * along;
                let dist = cx.hypot(cy);
                if dist < sh_r {
                    let norm_d = dist * inv_sh_r;
                    let falloff = (1.0 - norm_d * norm_d).max(0.0);
                    let idx = (row_off + px) * 3;
                    darken_over(buf, idx, 1.0 - sh_strength * falloff * falloff);
                }
            }
        }
    }

    // 3. 3D Physical 3-Ply Twisted Thread Capsule.
    // Studio top-left lamp L = normalize(-0.52, -0.60, 0.61), Half-vector H = normalize(L + (0,0,1)).
    const LX: f32 = -0.517_8;
    const LY: f32 = -0.597_4;
    const LZ: f32 = 0.612_4;
    const HX: f32 = -0.290_7;
    const HY: f32 = -0.335_4;
    const HZ: f32 = 0.896_1;

    // Kajiya-Kay directional filament anisotropy: stitches perpendicular to lamp catch rich satin luster.
    let t_dot_h = tx * HX + ty * HY;
    let sin_th = (1.0 - t_dot_h * t_dot_h).max(0.0).sqrt();
    let angle_luster = 0.93 + 0.09 * sin_th;

    let sheen = seg.sheen.clamp(0.0, 1.0);
    let under_mul = if seg.is_underlay { 0.76 } else { 1.0 };
    let twist_amp = ((px_per_mm - 2.4) * 0.14).clamp(0.0, 0.24);
    let inv_px_per_mm = 1.0 / px_per_mm.max(0.5);
    let taper_len = (1.65 * r_px).min(len_px * 0.42).max(0.4);
    let pad = r_px + 1.2;

    let min_x = (seg.x0.min(seg.x1) - pad).floor().max(0.0) as usize;
    let max_x = ((seg.x0.max(seg.x1) + pad).ceil() as usize).min(w.saturating_sub(1));
    let min_y = (seg.y0.min(seg.y1) - pad).floor().max(0.0) as usize;
    let max_y = ((seg.y0.max(seg.y1) + pad).ceil() as usize).min(h.saturating_sub(1));

    // Tint broad satin specular partially with thread color (silk/rayon look) + pure white crisp glint.
    let spec_tint = mix3(seg.rgb, [1.0, 1.0, 1.0], 0.56);

    for py in min_y..=max_y {
        let ry = py as f32 + 0.5 - seg.y0;
        let row_off = py * w;
        for px in min_x..=max_x {
            let rx = px as f32 + 0.5 - seg.x0;
            let along_raw = rx * tx + ry * ty;
            let across = rx * nx2 + ry * ny2;

            // Quick reject outside capsule bounding band.
            if along_raw < -r_px - 0.8 || along_raw > len_px + r_px + 0.8 {
                continue;
            }
            if across.abs() > r_px + 0.8 {
                continue;
            }

            let along = along_raw.clamp(0.0, len_px);
            let d_end = along.min(len_px - along);
            let arch = smoothstep(0.0, taper_len, d_end);

            // Organic needle-entry taper: thread narrows smoothly as it dives into the fabric hole.
            let local_r = r_px * (0.64 + 0.36 * arch);
            let cap_dx = along_raw - along;
            let radial = cap_dx.hypot(across);
            let cov = smoothstep(local_r + 0.65, local_r - 0.65, radial);
            if cov <= 0.004 {
                continue;
            }

            let u = (across / local_r.max(0.25)).clamp(-1.0, 1.0);
            let nz = (1.0 - u * u).max(0.0).sqrt();

            // 3-ply spiral twist micro-relief along physical millimeter stitch length.
            let (twist_n, twist_shade) = if twist_amp > 0.005 {
                let along_mm = along * inv_px_per_mm;
                let phase = along_mm * 7.5 + u * 2.25;
                (
                    phase.sin() * twist_amp,
                    1.0 + phase.cos() * (twist_amp * 0.44),
                )
            } else {
                (0.0, 1.0)
            };

            // 3D surface normal on twisted cylinder.
            let mut n3x = nx2 * u + tx * twist_n;
            let mut n3y = ny2 * u + ty * twist_n;
            let mut n3z = nz;
            let nlen = (n3x * n3x + n3y * n3y + n3z * n3z).sqrt().max(1e-5);
            n3x /= nlen;
            n3y /= nlen;
            n3z /= nlen;

            let ndotl = (n3x * LX + n3y * LY + n3z * LZ).max(0.0);
            let ndoth = (n3x * HX + n3y * HY + n3z * HZ).max(0.0);

            let dip = 0.77 + 0.23 * arch;
            let rim = 0.70 + 0.30 * nz;
            let diffuse_gain =
                (0.32 + 0.74 * ndotl) * rim * dip * twist_shade * angle_luster * under_mul;

            // Broad anisotropic sheen + crisp glossy highlight along crown of thread.
            let spec_broad =
                sin_th.powf(5.0) * ndoth.powf(9.0) * (0.24 + 0.38 * sheen) * nz * dip * under_mul;
            let spec_crisp =
                sin_th.powf(10.0) * ndoth.powf(34.0) * (0.12 + 0.42 * sheen) * nz * dip * under_mul;

            let col = [
                (seg.rgb[0] * diffuse_gain + spec_tint[0] * spec_broad + spec_crisp)
                    .clamp(0.0, 1.0),
                (seg.rgb[1] * diffuse_gain + spec_tint[1] * spec_broad + spec_crisp)
                    .clamp(0.0, 1.0),
                (seg.rgb[2] * diffuse_gain + spec_tint[2] * spec_broad + spec_crisp)
                    .clamp(0.0, 1.0),
            ];

            let idx = (row_off + px) * 3;
            blend_over(buf, idx, col, cov);
        }
    }
}

/// Draw the brass tension screw & knurled thumb-nut hardware at 12 o'clock on the embroidery hoop.
#[allow(clippy::too_many_arguments)]
fn draw_brass_tension_clasp(
    buf: &mut [f32],
    w: usize,
    h: usize,
    origin_x: f32,
    origin_y: f32,
    view_cx: f32,
    view_cy: f32,
    px_per_mm: f32,
    hoop_top_y_mm: f32,
    ring_outer_w_mm: f32,
) {
    let clasp_y_mm = hoop_top_y_mm + ring_outer_w_mm + 2.8;
    let rod_half_len_mm = 9.5f32;
    let rod_half_h_mm = 1.35f32;
    let lug_w_mm = 2.6f32;
    let lug_gap_mm = 1.4f32;
    let lug_h_mm = 5.4f32;
    let nut_x0_mm = 5.0f32;
    let nut_x1_mm = 9.6f32;
    let nut_half_h_mm = 2.75f32;

    let min_x_mm = -rod_half_len_mm - 2.5;
    let max_x_mm = nut_x1_mm + 2.5;
    let min_y_mm = hoop_top_y_mm + ring_outer_w_mm - 2.0;
    let max_y_mm = clasp_y_mm + nut_half_h_mm + 2.5;

    let px_min = ((origin_x + (min_x_mm - view_cx) * px_per_mm).floor() as isize).max(0) as usize;
    let px_max = (((origin_x + (max_x_mm - view_cx) * px_per_mm).ceil() as isize)
        .min(w as isize - 1))
    .max(0) as usize;
    let py_min = ((origin_y - (max_y_mm - view_cy) * px_per_mm).floor() as isize).max(0) as usize;
    let py_max = (((origin_y - (min_y_mm - view_cy) * px_per_mm).ceil() as isize)
        .min(h as isize - 1))
    .max(0) as usize;

    if px_min > px_max || py_min > py_max {
        return;
    }

    let brass_shade = |u: f32, groove: f32| -> [f32; 3] {
        // Metallic cylindrical brass ramp: dark bronze -> raw brass -> bright champagne highlight -> warm shadow.
        let hi = (1.0 - ((u + 0.32) * 2.1).abs()).clamp(0.0, 1.0).powf(2.2);
        let dark = [0.40, 0.27, 0.10];
        let mid = [0.78, 0.58, 0.24];
        let bright = [0.98, 0.89, 0.62];
        let base = mix3(dark, mid, (0.55 + 0.45 * (1.0 - u.abs())).clamp(0.0, 1.0));
        let col = mix3(base, bright, hi * 0.85);
        [
            (col[0] * groove).clamp(0.0, 1.0),
            (col[1] * groove).clamp(0.0, 1.0),
            (col[2] * groove).clamp(0.0, 1.0),
        ]
    };

    for py in py_min..=py_max {
        let y_mm = view_cy - ((py as f32 + 0.5 - origin_y) / px_per_mm);
        let row_off = py * w;
        for px in px_min..=px_max {
            let x_mm = view_cx + ((px as f32 + 0.5 - origin_x) / px_per_mm);
            let idx = (row_off + px) * 3;

            // Left and right brass mounting lugs attached to outer hoop ring.
            let in_lug_y = y_mm >= hoop_top_y_mm + ring_outer_w_mm - 1.2
                && y_mm <= hoop_top_y_mm + ring_outer_w_mm + lug_h_mm;
            let in_left_lug = in_lug_y && x_mm >= -(lug_gap_mm + lug_w_mm) && x_mm <= -lug_gap_mm;
            let in_right_lug = in_lug_y && x_mm >= lug_gap_mm && x_mm <= (lug_gap_mm + lug_w_mm);

            // Knurled brass thumb-nut on right.
            let dy_rod = y_mm - clasp_y_mm;
            let in_nut = x_mm >= nut_x0_mm && x_mm <= nut_x1_mm && dy_rod.abs() <= nut_half_h_mm;

            // Horizontal threaded brass bolt.
            let in_rod = x_mm >= -rod_half_len_mm
                && x_mm <= nut_x0_mm + 0.5
                && dy_rod.abs() <= rod_half_h_mm;

            // Left bolt head cap.
            let in_head = x_mm >= -rod_half_len_mm - 1.6
                && x_mm <= -rod_half_len_mm
                && dy_rod.abs() <= rod_half_h_mm * 1.45;

            if in_nut {
                let u = (dy_rod / nut_half_h_mm).clamp(-1.0, 1.0);
                let knurl = 0.86 + 0.14 * ((x_mm * 7.0).sin() * (y_mm * 7.0).cos());
                let col = brass_shade(-u, knurl);
                blend_over(buf, idx, col, 0.96);
            } else if in_head {
                let u = (dy_rod / (rod_half_h_mm * 1.45)).clamp(-1.0, 1.0);
                let col = brass_shade(-u, 0.95);
                blend_over(buf, idx, col, 0.96);
            } else if in_left_lug || in_right_lug {
                let cx = if in_left_lug {
                    -(lug_gap_mm + lug_w_mm * 0.5)
                } else {
                    lug_gap_mm + lug_w_mm * 0.5
                };
                let u = ((x_mm - cx) / (lug_w_mm * 0.5)).clamp(-1.0, 1.0);
                let col = brass_shade(u, 0.94);
                blend_over(buf, idx, col, 0.96);
            } else if in_rod {
                let u = (dy_rod / rod_half_h_mm).clamp(-1.0, 1.0);
                let thread_groove = 0.84 + 0.16 * (x_mm * 9.5).sin();
                let col = brass_shade(-u, thread_groove);
                blend_over(buf, idx, col, 0.95);
            }
        }
    }
}

/// Render a `CompiledPlan` into a tightly packed RGB8 pixel buffer `(width, height, rgb_bytes)`.
/// Shared by both `render_preview_png` and `pdf_sheet::render_operator_pdf`.
pub fn render_preview_rgb_raw(
    plan: &CompiledPlan,
    width_px: u32,
    height_px: u32,
) -> (u32, u32, Vec<u8>) {
    let w = width_px.clamp(32, 4096) as usize;
    let h = height_px.clamp(32, 4096) as usize;

    // Collect drawable stitch segments in exact execution order.
    let blocks = split_plan_into_color_blocks(plan);
    let mut design_bounds = BBox::empty();
    let mut raw_segs: Vec<(f64, f64, f64, f64, ThreadColor, bool)> = Vec::new();

    for block in &blocks {
        let mut prev: Option<(f64, f64)> = None;
        for st in &block.stitches {
            match st.op {
                StitchOp::Normal => {
                    if st.x.is_finite() && st.y.is_finite() {
                        design_bounds.include(st.point());
                        if let Some((px, py)) = prev {
                            raw_segs.push((
                                px,
                                py,
                                st.x,
                                st.y,
                                block.thread.clone(),
                                st.is_underlay,
                            ));
                        }
                        prev = Some((st.x, st.y));
                    }
                }
                StitchOp::Jump
                | StitchOp::Trim
                | StitchOp::ColorChange { .. }
                | StitchOp::Stop
                | StitchOp::End => {
                    prev = None;
                }
            }
        }
    }

    let hoop_w = plan.hoop.width_mm.max(20.0) as f32;
    let hoop_h = plan.hoop.height_mm.max(20.0) as f32;
    let hoop_hw = hoop_w * 0.5;
    let hoop_hh = hoop_h * 0.5;
    let hoop_cr = plan.hoop.corner_radius_mm.max(0.0) as f32;
    let ring_inner_w = (hoop_w.min(hoop_h) * 0.032).clamp(2.8, 5.2);
    let ring_gap = 0.45f32;
    let ring_outer_w = ring_inner_w + ring_gap + (ring_inner_w * 1.15);

    // Choose framing: show the entire wooden hoop + brass clasp when design fits cleanly and isn't microscopic.
    let design_span = design_bounds.width().max(design_bounds.height()) as f32;
    let hoop_span = hoop_w.max(hoop_h);
    let fits_in_hoop = design_bounds.is_empty()
        || (design_bounds.min_x.abs().max(design_bounds.max_x.abs()) as f32 <= hoop_hw * 1.06
            && design_bounds.min_y.abs().max(design_bounds.max_y.abs()) as f32 <= hoop_hh * 1.06);
    let frame_hoop = fits_in_hoop && (design_bounds.is_empty() || design_span >= hoop_span * 0.22);

    let (view_cx, view_cy, px_per_mm, origin_x, origin_y) = if frame_hoop {
        let total_w_mm = hoop_w + ring_outer_w * 2.0 + 18.0;
        let total_h_mm = hoop_h + ring_outer_w * 2.0 + 26.0; // extra headroom for brass clasp
        let ppm = (w as f32 / total_w_mm).min(h as f32 / total_h_mm);
        // Shift slightly downward so top brass clasp has breathing room.
        (0.0f32, 3.0f32, ppm, w as f32 * 0.5, h as f32 * 0.5)
    } else {
        let b = design_bounds.normalized();
        let bw = (b.width() as f32).max(12.0);
        let bh = (b.height() as f32).max(12.0);
        let ppm = (w as f32 / (bw * 1.24)).min(h as f32 / (bh * 1.24));
        (
            b.center().x as f32,
            b.center().y as f32,
            ppm,
            w as f32 * 0.5,
            h as f32 * 0.5,
        )
    };

    // Layer 1: Studio table surface + stretched woven fabric + inner hoop cast shadow.
    let preset = plan.fabric.preset();
    let fabric_bg = rgb_u8_to_f32(parse_hex_rgb(&preset.bg_hex).unwrap_or((239, 231, 214)));
    let fabric_weave = rgb_u8_to_f32(parse_hex_rgb(&preset.weave_hex).unwrap_or((223, 211, 188)));
    let detail_fade = ((px_per_mm - 1.0) * 0.35).clamp(0.25, 1.0);

    let mut fb = vec![0.0f32; w * h * 3];
    let inv_ppm = 1.0 / px_per_mm.max(0.01);
    let inv_w = 1.0 / w as f32;
    let inv_h = 1.0 / h as f32;

    for py in 0..h {
        let y_mm = view_cy - ((py as f32 + 0.5 - origin_y) * inv_ppm);
        let vn = py as f32 * inv_h;
        let row_off = py * w;
        for px in 0..w {
            let x_mm = view_cx + ((px as f32 + 0.5 - origin_x) * inv_ppm);
            let un = px as f32 * inv_w;

            // Soft top-left studio lighting gradient across frame.
            let dx_c = un - 0.44;
            let dy_c = vn - 0.44;
            let vig = (1.04 - (dx_c * dx_c + dy_c * dy_c) * 0.30).clamp(0.84, 1.06);

            let sdf = hoop_sdf_mm(x_mm, y_mm, hoop_hw, hoop_hh, hoop_cr, plan.hoop.shape);

            let col = if sdf <= 0.6 {
                // Inside taut stretched fabric.
                let mut fcol = sample_fabric(
                    plan.fabric,
                    fabric_bg,
                    fabric_weave,
                    x_mm,
                    y_mm,
                    detail_fade,
                );
                // Inner shadow cast smoothly by top-left wooden hoop lip onto the stretched fabric.
                let inner_dist = (-sdf).max(0.0);
                if inner_dist < 7.5 {
                    let r_len = (x_mm * x_mm + y_mm * y_mm).sqrt().max(1.0);
                    let dir_tl = ((-x_mm / r_len) * 0.64 + (y_mm / r_len) * 0.76) * 0.5 + 0.5;
                    let shadow_bias = 0.42 + 0.68 * dir_tl;
                    let lip_sh =
                        1.0 - (1.0 - smoothstep(0.0, 7.0, inner_dist)) * 0.23 * shadow_bias;
                    fcol[0] *= lip_sh;
                    fcol[1] *= lip_sh;
                    fcol[2] *= lip_sh;
                }
                [
                    (fcol[0] * vig).clamp(0.0, 1.0),
                    (fcol[1] * vig).clamp(0.0, 1.0),
                    (fcol[2] * vig).clamp(0.0, 1.0),
                ]
            } else {
                // Warm charcoal studio worktable surface outside hoop, with hoop drop shadow.
                let table_base = [0.145, 0.160, 0.190];
                let table_noise = (hash2(px as i32, py as i32) - 0.5) * 0.014;
                let mut tcol = [
                    (table_base[0] * vig + table_noise).clamp(0.0, 1.0),
                    (table_base[1] * vig + table_noise).clamp(0.0, 1.0),
                    (table_base[2] * vig + table_noise).clamp(0.0, 1.0),
                ];
                // Cast shadow offset toward bottom-right (+2.2 mm X, -3.2 mm Y in Y-up mm).
                let sh_sdf = hoop_sdf_mm(
                    x_mm - 2.2,
                    y_mm + 3.2,
                    hoop_hw,
                    hoop_hh,
                    hoop_cr,
                    plan.hoop.shape,
                );
                let out_sh = sh_sdf - ring_outer_w;
                if out_sh < 10.0 {
                    let sh_alpha = (1.0 - smoothstep(-1.0, 9.5, out_sh)) * 0.52;
                    let mult = 1.0 - sh_alpha;
                    tcol[0] *= mult;
                    tcol[1] *= mult;
                    tcol[2] *= mult;
                }
                tcol
            };

            let idx = (row_off + px) * 3;
            fb[idx] = col[0];
            fb[idx + 1] = col[1];
            fb[idx + 2] = col[2];
        }
    }

    // Layer 2: Stitched 3D physical threads (exact execution order).
    let segs: Vec<RenderSegment> = raw_segs
        .into_iter()
        .map(|(x0, y0, x1, y1, thread, is_underlay)| RenderSegment {
            x0: origin_x + (x0 as f32 - view_cx) * px_per_mm,
            y0: origin_y - (y0 as f32 - view_cy) * px_per_mm,
            x1: origin_x + (x1 as f32 - view_cx) * px_per_mm,
            y1: origin_y - (y1 as f32 - view_cy) * px_per_mm,
            rgb: rgb_u8_to_f32((thread.r, thread.g, thread.b)),
            sheen: thread.sheen,
            weight: thread.weight,
            is_underlay,
        })
        .collect();

    for seg in &segs {
        draw_thread_segment(&mut fb, w, h, seg, px_per_mm);
    }

    // Layer 3: Beechwood tambour hoop rings & brass tension screw hardware.
    let aa_mm = 1.2 * inv_ppm;
    for py in 0..h {
        let y_mm = view_cy - ((py as f32 + 0.5 - origin_y) * inv_ppm);
        let row_off = py * w;
        for px in 0..w {
            let x_mm = view_cx + ((px as f32 + 0.5 - origin_x) * inv_ppm);
            let sdf = hoop_sdf_mm(x_mm, y_mm, hoop_hw, hoop_hh, hoop_cr, plan.hoop.shape);
            if sdf < -aa_mm || sdf > ring_outer_w + aa_mm {
                continue;
            }
            let idx = (row_off + px) * 3;
            let cov = smoothstep(-aa_mm, aa_mm, sdf)
                * smoothstep(ring_outer_w + aa_mm, ring_outer_w - aa_mm, sdf);
            if cov <= 0.004 {
                continue;
            }

            // Split gap at 12 o'clock on the outer wood ring for the brass tension clasp.
            let in_top_split =
                sdf > ring_inner_w + ring_gap * 0.5 && y_mm > 0.0 && x_mm.abs() < 1.35;

            let wood_col = if in_top_split {
                [0.10, 0.09, 0.08]
            } else if sdf < ring_inner_w {
                let t = (sdf / ring_inner_w).clamp(0.0, 1.0);
                sample_beechwood(x_mm, y_mm, sdf, t, false)
            } else if sdf < ring_inner_w + ring_gap {
                [0.24, 0.16, 0.09]
            } else {
                let t = ((sdf - (ring_inner_w + ring_gap))
                    / (ring_outer_w - ring_inner_w - ring_gap).max(0.5))
                .clamp(0.0, 1.0);
                sample_beechwood(x_mm, y_mm, sdf, t, true)
            };

            blend_over(&mut fb, idx, wood_col, cov);
        }
    }

    // Draw brass tension clasp at top center of hoop.
    let hoop_top_y = match plan.hoop.shape {
        HoopShape::Round => hoop_hw.min(hoop_hh),
        _ => hoop_hh,
    };
    draw_brass_tension_clasp(
        &mut fb,
        w,
        h,
        origin_x,
        origin_y,
        view_cx,
        view_cy,
        px_per_mm,
        hoop_top_y,
        ring_outer_w,
    );

    // Pack into tightly packed RGB8 bytes.
    let mut rgb_out = vec![0u8; w * h * 3];
    for (dst, src) in rgb_out
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(fb.as_chunks::<3>().0.iter())
    {
        dst[0] = (src[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        dst[1] = (src[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        dst[2] = (src[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    }

    (w as u32, h as u32, rgb_out)
}

/// Render a `CompiledPlan` as a photorealistic 3D stitched embroidery PNG.
pub fn render_preview_png(
    plan: &CompiledPlan,
    width_px: u32,
    height_px: u32,
) -> TambourResult<Vec<u8>> {
    let (w, h, rgb) = render_preview_rgb_raw(plan, width_px, height_px);
    let mut buf = Vec::with_capacity((w * h) as usize);
    {
        let mut enc = png::Encoder::new(&mut buf, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_filter(png::FilterType::Sub);
        let mut writer = enc.write_header().map_err(|e| TambourError::Format {
            format: "png".into(),
            message: e.to_string(),
        })?;
        writer
            .write_image_data(&rgb)
            .map_err(|e| TambourError::Format {
                format: "png".into(),
                message: e.to_string(),
            })?;
    }
    Ok(buf)
}
