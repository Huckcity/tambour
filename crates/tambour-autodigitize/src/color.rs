//! Perceptual CIELAB (D65) color conversions, CIEDE2000 distance, and thread spool snapping.

use tambour_model::{ThreadBrand, ThreadColor};

/// A color in CIE L*a*b* space (D65 2° standard observer).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lab {
    pub l: f64,
    pub a: f64,
    pub b: f64,
}

impl Lab {
    #[inline]
    pub const fn new(l: f64, a: f64, b: f64) -> Self {
        Self { l, a, b }
    }

    /// Convert an 8-bit sRGB triple to CIELAB (D65).
    #[inline]
    pub fn from_srgb(r: u8, g: u8, b: u8) -> Self {
        let rl = srgb_u8_to_linear(r);
        let gl = srgb_u8_to_linear(g);
        let bl = srgb_u8_to_linear(b);

        // sRGB (D65) to CIE XYZ
        let x = 0.412_456_4 * rl + 0.357_576_1 * gl + 0.180_437_5 * bl;
        let y = 0.212_672_9 * rl + 0.715_152_2 * gl + 0.072_175_0 * bl;
        let z = 0.019_333_9 * rl + 0.119_192_0 * gl + 0.950_304_1 * bl;

        // Reference white D65
        const XN: f64 = 0.950_47;
        const YN: f64 = 1.000_00;
        const ZN: f64 = 1.088_83;

        let fx = lab_f(x / XN);
        let fy = lab_f(y / YN);
        let fz = lab_f(z / ZN);

        Self {
            l: 116.0 * fy - 16.0,
            a: 500.0 * (fx - fy),
            b: 200.0 * (fy - fz),
        }
    }

    /// Convert CIELAB (D65) back to clamped 8-bit sRGB.
    pub fn to_srgb(self) -> [u8; 3] {
        const XN: f64 = 0.950_47;
        const YN: f64 = 1.000_00;
        const ZN: f64 = 1.088_83;

        let fy = (self.l + 16.0) / 116.0;
        let fx = fy + self.a / 500.0;
        let fz = fy - self.b / 200.0;

        let x = XN * lab_f_inv(fx);
        let y = YN * lab_f_inv(fy);
        let z = ZN * lab_f_inv(fz);

        let rl = 3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z;
        let gl = -0.969_266_0 * x + 1.876_010_8 * y + 0.041_556_0 * z;
        let bl = 0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z;

        [
            linear_to_srgb_u8(rl),
            linear_to_srgb_u8(gl),
            linear_to_srgb_u8(bl),
        ]
    }

    /// Squared CIE76 Euclidean distance in Lab space (fast inner-loop metric).
    #[inline]
    pub fn delta_e76_sq(self, other: Self) -> f64 {
        let dl = self.l - other.l;
        let da = self.a - other.a;
        let db = self.b - other.b;
        dl * dl + da * da + db * db
    }

    /// CIE76 Euclidean perceptual distance ΔE*ab.
    #[inline]
    pub fn delta_e76(self, other: Self) -> f64 {
        self.delta_e76_sq(other).sqrt()
    }

    /// Full CIEDE2000 perceptual color difference (Sharma, Wu, Dalal 2005).
    pub fn delta_e2000(self, other: Self) -> f64 {
        let c1 = (self.a * self.a + self.b * self.b).sqrt();
        let c2 = (other.a * other.a + other.b * other.b).sqrt();
        let c_bar = 0.5 * (c1 + c2);
        let c_bar7 = c_bar.powi(7);
        const POW25_7: f64 = 6_103_515_625.0; // 25^7
        let g = 0.5 * (1.0 - (c_bar7 / (c_bar7 + POW25_7)).sqrt());

        let a1p = (1.0 + g) * self.a;
        let a2p = (1.0 + g) * other.a;
        let c1p = (a1p * a1p + self.b * self.b).sqrt();
        let c2p = (a2p * a2p + other.b * other.b).sqrt();

        let h1p = hue_angle_deg(self.b, a1p);
        let h2p = hue_angle_deg(other.b, a2p);

        let dlp = other.l - self.l;
        let dcp = c2p - c1p;

        let dhp = if c1p * c2p == 0.0 {
            0.0
        } else {
            let diff = h2p - h1p;
            if diff.abs() <= 180.0 {
                diff
            } else if diff > 180.0 {
                diff - 360.0
            } else {
                diff + 360.0
            }
        };

        let d_cap_hp = 2.0 * (c1p * c2p).sqrt() * (0.5 * dhp.to_radians()).sin();

        let l_bar_p = 0.5 * (self.l + other.l);
        let c_bar_p = 0.5 * (c1p + c2p);

        let h_bar_p = if c1p * c2p == 0.0 {
            h1p + h2p
        } else if (h1p - h2p).abs() <= 180.0 {
            0.5 * (h1p + h2p)
        } else if h1p + h2p < 360.0 {
            0.5 * (h1p + h2p + 360.0)
        } else {
            0.5 * (h1p + h2p - 360.0)
        };

        let t = 1.0 - 0.17 * (h_bar_p - 30.0).to_radians().cos()
            + 0.24 * (2.0 * h_bar_p).to_radians().cos()
            + 0.32 * (3.0 * h_bar_p + 6.0).to_radians().cos()
            - 0.20 * (4.0 * h_bar_p - 63.0).to_radians().cos();

        let d_theta = 30.0 * (-(((h_bar_p - 275.0) / 25.0).powi(2))).exp();
        let c_bar_p7 = c_bar_p.powi(7);
        let rc = 2.0 * (c_bar_p7 / (c_bar_p7 + POW25_7)).sqrt();

        let l_term = (l_bar_p - 50.0).powi(2);
        let sl = 1.0 + (0.015 * l_term) / (20.0 + l_term).sqrt();
        let sc = 1.0 + 0.045 * c_bar_p;
        let sh = 1.0 + 0.015 * c_bar_p * t;
        let rt = -(2.0 * d_theta.to_radians()).sin() * rc;

        let dl_term = dlp / sl;
        let dc_term = dcp / sc;
        let dh_term = d_cap_hp / sh;

        (dl_term * dl_term + dc_term * dc_term + dh_term * dh_term + rt * dc_term * dh_term)
            .max(0.0)
            .sqrt()
    }
}

#[inline]
fn srgb_u8_to_linear(v: u8) -> f64 {
    let c = f64::from(v) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb_u8(c: f64) -> u8 {
    let clamped = c.clamp(0.0, 1.0);
    let s = if clamped <= 0.003_130_8 {
        12.92 * clamped
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

#[inline]
fn lab_f(t: f64) -> f64 {
    const EPSILON: f64 = 216.0 / 24_389.0; // 0.008856451679...
    const KAPPA: f64 = 24_389.0 / 27.0;
    if t > EPSILON {
        t.cbrt()
    } else {
        (KAPPA * t + 16.0) / 116.0
    }
}

#[inline]
fn lab_f_inv(f: f64) -> f64 {
    const DELTA: f64 = 6.0 / 29.0;
    if f > DELTA {
        f * f * f
    } else {
        3.0 * DELTA * DELTA * (f - 4.0 / 29.0)
    }
}

#[inline]
fn hue_angle_deg(b: f64, ap: f64) -> f64 {
    if b == 0.0 && ap == 0.0 {
        0.0
    } else {
        let mut h = b.atan2(ap).to_degrees();
        if h < 0.0 {
            h += 360.0;
        }
        h
    }
}

/// Find the closest thread in a brand catalog using CIEDE2000 perceptual distance.
pub fn nearest_thread_lab(brand: ThreadBrand, target: Lab) -> ThreadColor {
    let catalog = tambour_lettering::thread_catalog(brand);
    if catalog.is_empty() {
        let [r, g, b] = target.to_srgb();
        return tambour_lettering::nearest_thread(brand, r, g, b);
    }
    catalog
        .into_iter()
        .min_by(|a, b| {
            let da = target.delta_e2000(Lab::from_srgb(a.r, a.g, a.b));
            let db = target.delta_e2000(Lab::from_srgb(b.r, b.g, b.b));
            da.total_cmp(&db)
        })
        .unwrap_or_else(|| {
            let [r, g, b] = target.to_srgb();
            ThreadColor::from_rgb("t_custom", "Matched Thread", r, g, b)
        })
}

/// Result of snapping perceptual clusters to distinct physical thread spools.
#[derive(Debug, Clone)]
pub struct ThreadSnapResult {
    /// Final distinct thread colors (indexed by compact label `0..threads.len()`).
    pub threads: Vec<ThreadColor>,
    /// Mapping from original cluster index to final compact thread label index.
    pub cluster_to_thread: Vec<usize>,
}

/// Snap cluster centroids (weighted by pixel count) to physical threads from `brand`.
///
/// Larger clusters get priority pick of their closest physical spool. Smaller clusters
/// prefer distinct unused spools when a close unused match exists (`ΔE2000` within penalty
/// tolerance), or merge cleanly onto the shared spool if no distinct close thread exists.
pub fn snap_clusters_to_threads(
    brand: ThreadBrand,
    centroids: &[Lab],
    weights: &[usize],
) -> ThreadSnapResult {
    let catalog = tambour_lettering::thread_catalog(brand);
    if centroids.is_empty() {
        return ThreadSnapResult {
            threads: Vec::new(),
            cluster_to_thread: Vec::new(),
        };
    }

    if catalog.is_empty() {
        let threads: Vec<ThreadColor> = centroids
            .iter()
            .enumerate()
            .map(|(i, lab)| {
                let [r, g, b] = lab.to_srgb();
                ThreadColor::from_rgb(
                    format!("t_auto_{i}"),
                    format!("Auto Thread {}", i + 1),
                    r,
                    g,
                    b,
                )
            })
            .collect();
        let cluster_to_thread = (0..centroids.len()).collect();
        return ThreadSnapResult {
            threads,
            cluster_to_thread,
        };
    }

    let catalog_labs: Vec<Lab> = catalog
        .iter()
        .map(|t| Lab::from_srgb(t.r, t.g, t.b))
        .collect();

    // Order clusters by descending pixel count (deterministic tie-break by cluster index).
    let mut order: Vec<usize> = (0..centroids.len()).collect();
    order.sort_by(|&a, &b| {
        let wa = weights.get(a).copied().unwrap_or(0);
        let wb = weights.get(b).copied().unwrap_or(0);
        wb.cmp(&wa).then_with(|| a.cmp(&b))
    });

    let mut used_catalog_idx: Vec<Option<usize>> = vec![None; catalog.len()];
    let mut threads: Vec<ThreadColor> = Vec::new();
    let mut cluster_to_thread = vec![0usize; centroids.len()];

    for &ci in &order {
        let target = centroids[ci];

        // Find overall best and best unused catalog thread by CIEDE2000.
        let mut best_all_idx = 0usize;
        let mut best_all_de = f64::INFINITY;
        let mut best_unused_idx: Option<usize> = None;
        let mut best_unused_de = f64::INFINITY;

        for (cat_i, &cat_lab) in catalog_labs.iter().enumerate() {
            let de = target.delta_e2000(cat_lab);
            if de < best_all_de {
                best_all_de = de;
                best_all_idx = cat_i;
            }
            if used_catalog_idx[cat_i].is_none() && de < best_unused_de {
                best_unused_de = de;
                best_unused_idx = Some(cat_i);
            }
        }

        // Prefer an unused thread if it's a reasonable perceptual match; otherwise merge
        // with the already-assigned spool so we never pick a wildly wrong hue.
        let chosen_cat_idx = if used_catalog_idx[best_all_idx].is_none() {
            best_all_idx
        } else if let Some(unused_i) = best_unused_idx {
            if best_unused_de <= best_all_de + 14.0 && best_unused_de <= 32.0 {
                unused_i
            } else {
                best_all_idx
            }
        } else {
            best_all_idx
        };

        let compact_idx = if let Some(existing) = used_catalog_idx[chosen_cat_idx] {
            existing
        } else {
            let idx = threads.len();
            used_catalog_idx[chosen_cat_idx] = Some(idx);
            threads.push(catalog[chosen_cat_idx].clone());
            idx
        };

        cluster_to_thread[ci] = compact_idx;
    }

    ThreadSnapResult {
        threads,
        cluster_to_thread,
    }
}

/// Find a crisp dark outline thread in the selected brand catalog.
pub fn outline_thread_for_brand(brand: ThreadBrand) -> ThreadColor {
    nearest_thread_lab(brand, Lab::from_srgb(26, 28, 34))
}
