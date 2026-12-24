//! Procedural 256×256 coastal sunset circular badge sample PNG for Showcase #17
//! (`sunset-autodigitize`).

use image::{ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;

/// Generate a crisp 256×256 PNG coastal sunset circular badge on a transparent canvas:
/// - Warm ivory circular border ring (`t_ivory` — produces an outer fill with interior hole)
/// - Warm terracotta sunset sky band (`t_coral`)
/// - Golden sun disc + tapered horizontal reflection shimmer bars (`t_gold` — fill + satin!)
/// - Layered deep-navy ocean (`t_navy`) + sculpted storm-slate wave ribbons (`t_slate` — satin!)
/// - Silhouetted dark pine headland with coastal pine spires (`t_forest`)
/// - Delicate soaring coastal gull arc in the upper sky (`t_navy` — triple-bean run!)
pub fn generate_sample_sunset_png() -> Vec<u8> {
    const SIZE: u32 = 256;
    const CX: f64 = 128.0;
    const CY: f64 = 128.0;
    const R_OUTER: f64 = 116.0;
    const R_INNER: f64 = 104.0;
    const HORIZON_Y: f64 = 144.0;

    // Six crisp Madeira-aligned embroidery colors (zero anti-aliasing fringes).
    const TRANSPARENT: Rgba<u8> = Rgba([0, 0, 0, 0]);
    const CREAM_RING: Rgba<u8> = Rgba([243, 238, 224, 255]); // Warm Ivory (1002)
    const TERRACOTTA_SKY: Rgba<u8> = Rgba([214, 77, 50, 255]); // Koi Vermilion (1039)
    const GOLDEN_SUN: Rgba<u8> = Rgba([224, 162, 50, 255]); // Raw Brass / Honey Gold (1070)
    const DEEP_NAVY: Rgba<u8> = Rgba([27, 42, 74, 255]); // Midnight Navy (1043)
    const SLATE_WAVE: Rgba<u8> = Rgba([94, 114, 134, 255]); // Storm Slate (1011)
    const PINE_HEADLAND: Rgba<u8> = Rgba([42, 104, 72, 255]); // Pine Forest (1370)

    let mut img = RgbaImage::new(SIZE, SIZE);

    for (ux, uy, px) in img.enumerate_pixels_mut() {
        let x = f64::from(ux) + 0.5;
        let y = f64::from(uy) + 0.5;
        let dx = x - CX;
        let dy = y - CY;
        let r2 = dx * dx + dy * dy;

        if r2 > R_OUTER * R_OUTER {
            *px = TRANSPARENT;
            continue;
        }
        if r2 >= R_INNER * R_INNER {
            *px = CREAM_RING;
            continue;
        }

        // Base sky vs ocean split at horizon.
        let mut color = if y < HORIZON_Y {
            TERRACOTTA_SKY
        } else {
            DEEP_NAVY
        };

        // Golden sun disc dipping toward the horizon in upper-center sky.
        if y < HORIZON_Y {
            let sdx = x - 128.0;
            let sdy = y - 118.0;
            if sdx * sdx + sdy * sdy <= 31.0 * 31.0 {
                color = GOLDEN_SUN;
            }
        }

        // Delicate soaring coastal seabird gull arc in upper-right sky (~2.2px stroke -> Run).
        if y < 96.0 && is_seabird_arc(x, y, 174.0, 68.0, 15.0) {
            color = DEEP_NAVY;
        }

        // Layered ocean details below horizon.
        if y >= HORIZON_Y {
            // Sculpted storm-slate wave ribbons (curved narrow bands -> Satin columns).
            if in_wave_ribbon(x, y, 42.0, 102.0, 194.0, 5.0, 0.09, 3.4) {
                color = SLATE_WAVE;
            }
            if in_wave_ribbon(x, y, 154.0, 212.0, 196.0, 5.0, 0.09, 3.4) {
                color = SLATE_WAVE;
            }
            // Lower deep-water slate trough hugging the bottom curve of the medallion.
            let trough_y = 216.0 + 3.5 * ((x - 128.0) * 0.06).cos();
            if y >= trough_y {
                color = SLATE_WAVE;
            }

            // Three tapered golden sun-reflection shimmer bars (rounded-end Satin bars).
            if in_capsule(x, y, 90.0, 159.0, 166.0, 159.0, 3.6)
                || in_capsule(x, y, 102.0, 173.0, 154.0, 173.0, 3.2)
                || in_capsule(x, y, 112.0, 186.0, 144.0, 186.0, 2.8)
            {
                color = GOLDEN_SUN;
            }
        }

        // Silhouetted dark pine coastal headland on the left + distant pine promontory on right.
        if is_left_headland(x, y, HORIZON_Y) || is_right_promontory(x, y, HORIZON_Y) {
            color = PINE_HEADLAND;
        }

        *px = color;
    }

    let mut out = Vec::new();
    let _ = img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png);
    out
}

/// Smooth sinusoidal wave ribbon with softly rounded endcaps.
#[allow(clippy::too_many_arguments)]
fn in_wave_ribbon(
    x: f64,
    y: f64,
    x_start: f64,
    x_end: f64,
    y_base: f64,
    amp: f64,
    freq: f64,
    half_thick: f64,
) -> bool {
    if x < x_start - half_thick || x > x_end + half_thick {
        return false;
    }
    let xc = x.clamp(x_start, x_end);
    let wy = y_base + amp * ((xc - x_start) * freq).sin();
    let dx = x - xc;
    let dy = y - wy;
    dx * dx + dy * dy <= half_thick * half_thick
}

/// Rounded horizontal/angled capsule predicate.
fn in_capsule(x: f64, y: f64, x1: f64, y1: f64, x2: f64, y2: f64, r: f64) -> bool {
    let abx = x2 - x1;
    let aby = y2 - y1;
    let l2 = abx * abx + aby * aby;
    let t = if l2 <= 1e-9 {
        0.0
    } else {
        (((x - x1) * abx + (y - y1) * aby) / l2).clamp(0.0, 1.0)
    };
    let px = x1 + t * abx;
    let py = y1 + t * aby;
    let dx = x - px;
    let dy = y - py;
    dx * dx + dy * dy <= r * r
}

/// Crisp M-shaped soaring seabird wing arc (~2px thick).
fn is_seabird_arc(x: f64, y: f64, cx: f64, cy: f64, half_span: f64) -> bool {
    let dx = (x - cx).abs();
    if dx > half_span {
        return false;
    }
    let u = dx / half_span; // 0 at body, 1 at wingtip
    // Gentle arch rising to midpoint then dipping toward wingtip.
    let wing_y = cy - 6.0 * (u * std::f64::consts::PI).sin() + 1.5 * u;
    (y - wing_y).abs() <= 1.15
}

/// Left coastal bluff rising cleanly from the horizon with three silhouetted pine spires.
fn is_left_headland(x: f64, y: f64, horizon_y: f64) -> bool {
    if y > horizon_y + 0.5 || x > 106.0 {
        return false;
    }
    // Smooth coastal bluff slope from left edge down to water at x = 104.
    let bluff_t = ((x - 24.0) / 80.0).clamp(0.0, 1.0);
    let bluff_top = 114.0 + 30.0 * (bluff_t * bluff_t * (3.0 - 2.0 * bluff_t));
    if y >= bluff_top {
        return true;
    }

    // Three layered coastal pine silhouettes anchored solidly into the bluff.
    in_pine_tree(x, y, 48.0, 74.0, 132.0, 13.5)
        || in_pine_tree(x, y, 68.0, 82.0, 140.0, 12.5)
        || in_pine_tree(x, y, 85.0, 96.0, 144.0, 10.0)
}

/// Distant rocky coastal promontory with one pine spire on the right horizon.
fn is_right_promontory(x: f64, y: f64, horizon_y: f64) -> bool {
    if y > horizon_y + 0.5 || x < 174.0 {
        return false;
    }
    let t = ((232.0 - x) / 58.0).clamp(0.0, 1.0);
    let bluff_top = 122.0 + 22.0 * (t * t * (3.0 - 2.0 * t));
    if y >= bluff_top {
        return true;
    }
    in_pine_tree(x, y, 206.0, 94.0, 144.0, 10.5)
}

/// Bold 3-tier embroidered pine tree spire tapering cleanly to a crisp tip.
fn in_pine_tree(x: f64, y: f64, cx: f64, top_y: f64, base_y: f64, max_half_w: f64) -> bool {
    if y < top_y || y > base_y {
        return false;
    }
    let h = (base_y - top_y).max(1.0);
    let t = (y - top_y) / h; // 0 at spire tip, 1 at base
    let tier_wave = if t < 0.34 {
        (t / 0.34) * 0.52
    } else if t < 0.66 {
        0.26 + ((t - 0.34) / 0.32) * 0.52
    } else {
        0.44 + ((t - 0.66) / 0.34) * 0.56
    };
    let half_w = (max_half_w * tier_wave).max(0.85);
    (x - cx).abs() <= half_w
}
