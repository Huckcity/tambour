//! Image preprocessing, smart background detection, edge-preserving smoothing,
//! and deterministic CIELAB k-means++ color quantization.

use std::collections::{HashMap, VecDeque};
use tambour_model::{AutoDigitizeOptions, TambourError, TambourResult, ThreadColor};

use crate::color::{Lab, snap_clusters_to_threads};

/// Maximum working grid dimension along the longest image edge.
pub const MAX_WORKING_DIM: u32 = 320;

/// Alpha threshold below which a pixel is considered transparent background.
const ALPHA_THRESHOLD: u8 = 128;

/// Maximum CIELAB ΔE76 distance for border-connected uniform background flood-fill.
const BG_FLOOD_DELTA_E: f64 = 14.0;

/// Preprocessed RGBA image on the bounded working grid.
#[derive(Debug, Clone)]
pub struct WorkingImage {
    pub width: usize,
    pub height: usize,
    /// Packed RGBA bytes (`width * height * 4`).
    pub rgba: Vec<u8>,
}

/// Quantized label grid ready for connected-component extraction and contour tracing.
#[derive(Debug, Clone)]
pub struct QuantizedImage {
    pub width: usize,
    pub height: usize,
    /// Per-pixel color label (`-1` = background, `0..threads.len()` = thread index).
    pub labels: Vec<i32>,
    /// Matched physical thread spools corresponding to labels `0..threads.len()`.
    pub threads: Vec<ThreadColor>,
    /// Foreground bounding box `(min_x, min_y, max_x, max_y)` inclusive in working pixels.
    pub fg_bounds: (usize, usize, usize, usize),
}

/// Downscale an RGBA buffer safely if its longest edge exceeds `MAX_WORKING_DIM`,
/// preserving aspect ratio with premultiplied-alpha area averaging.
pub fn downscale_rgba(rgba: &[u8], width: u32, height: u32) -> TambourResult<WorkingImage> {
    if width == 0 || height == 0 {
        return Err(TambourError::InvalidInput(
            "Image dimensions must be non-zero".into(),
        ));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| TambourError::InvalidInput("Image dimensions overflow".into()))?;
    if rgba.len() < expected {
        return Err(TambourError::InvalidInput(format!(
            "RGBA buffer too small: got {} bytes, expected at least {expected}",
            rgba.len()
        )));
    }

    let max_dim = width.max(height);
    if max_dim <= MAX_WORKING_DIM {
        return Ok(WorkingImage {
            width: width as usize,
            height: height as usize,
            rgba: rgba[..expected].to_vec(),
        });
    }

    let scale = f64::from(MAX_WORKING_DIM) / f64::from(max_dim);
    let new_w = ((f64::from(width) * scale).round() as usize).max(1);
    let new_h = ((f64::from(height) * scale).round() as usize).max(1);

    let src_w = width as usize;
    let src_h = height as usize;
    let mut out = vec![0u8; new_w * new_h * 4];

    for dy in 0..new_h {
        let y0 = (dy as f64) * (src_h as f64) / (new_h as f64);
        let y1 = ((dy + 1) as f64) * (src_h as f64) / (new_h as f64);
        let sy_start = (y0.floor() as usize).min(src_h - 1);
        let sy_end = (y1.ceil() as usize).clamp(sy_start + 1, src_h);

        for dx in 0..new_w {
            let x0 = (dx as f64) * (src_w as f64) / (new_w as f64);
            let x1 = ((dx + 1) as f64) * (src_w as f64) / (new_w as f64);
            let sx_start = (x0.floor() as usize).min(src_w - 1);
            let sx_end = (x1.ceil() as usize).clamp(sx_start + 1, src_w);

            let mut sum_w = 0.0f64;
            let mut sum_a = 0.0f64;
            let mut sum_r = 0.0f64;
            let mut sum_g = 0.0f64;
            let mut sum_b = 0.0f64;

            for sy in sy_start..sy_end {
                let wy = ((sy + 1) as f64).min(y1) - (sy as f64).max(y0);
                let wy = wy.max(0.0);
                for sx in sx_start..sx_end {
                    let wx = ((sx + 1) as f64).min(x1) - (sx as f64).max(x0);
                    let w = (wx.max(0.0)) * wy;
                    if w <= 0.0 {
                        continue;
                    }
                    let idx = (sy * src_w + sx) * 4;
                    let a = f64::from(rgba[idx + 3]) / 255.0;
                    sum_w += w;
                    sum_a += w * a;
                    sum_r += w * a * f64::from(rgba[idx]);
                    sum_g += w * a * f64::from(rgba[idx + 1]);
                    sum_b += w * a * f64::from(rgba[idx + 2]);
                }
            }

            let dst = (dy * new_w + dx) * 4;
            if sum_w > 0.0 && sum_a > 1e-6 {
                out[dst] = (sum_r / sum_a).round().clamp(0.0, 255.0) as u8;
                out[dst + 1] = (sum_g / sum_a).round().clamp(0.0, 255.0) as u8;
                out[dst + 2] = (sum_b / sum_a).round().clamp(0.0, 255.0) as u8;
                out[dst + 3] = ((sum_a / sum_w) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    Ok(WorkingImage {
        width: new_w,
        height: new_h,
        rgba: out,
    })
}

/// Compute a boolean background mask (`true` = background, `false` = foreground).
///
/// Transparent pixels (`alpha < 128`) are always treated as background. When
/// `remove_background` is `true`, we also inspect opaque border pixels for a
/// uniform surround color and flood-fill border-connected pixels within ΔE76 < 14.
pub fn detect_background_mask(img: &WorkingImage, remove_background: bool) -> Vec<bool> {
    let w = img.width;
    let h = img.height;
    let n = w * h;
    let mut is_bg = vec![false; n];

    // Step 1: Mark transparent pixels as background.
    for i in 0..n {
        if img.rgba[i * 4 + 3] < ALPHA_THRESHOLD {
            is_bg[i] = true;
        }
    }

    if !remove_background || w < 2 || h < 2 {
        return is_bg;
    }

    // Step 2: Gather all border pixel indices and inspect opaque border colors.
    let mut border_indices = Vec::with_capacity(2 * (w + h));
    for x in 0..w {
        border_indices.push(x);
        if h > 1 {
            border_indices.push((h - 1) * w + x);
        }
    }
    for y in 1..h.saturating_sub(1) {
        border_indices.push(y * w);
        if w > 1 {
            border_indices.push(y * w + (w - 1));
        }
    }

    let opaque_border: Vec<(usize, Lab)> = border_indices
        .iter()
        .copied()
        .filter(|&idx| !is_bg[idx])
        .map(|idx| {
            let p = idx * 4;
            (
                idx,
                Lab::from_srgb(img.rgba[p], img.rgba[p + 1], img.rgba[p + 2]),
            )
        })
        .collect();

    // If the border is already predominantly transparent (e.g., circular badge on transparent
    // canvas), skip opaque flood-fill so we don't accidentally eat foreground pixels touching
    // a single border edge.
    if opaque_border.is_empty() || opaque_border.len() * 5 < border_indices.len() {
        return is_bg;
    }

    // Find the dominant border color via coarse Lab quantization (8-unit cells).
    type LabBucket = (usize, f64, f64, f64);
    let mut buckets: HashMap<(i32, i32, i32), LabBucket> = HashMap::new();
    for &(_, lab) in &opaque_border {
        let key = (
            (lab.l / 8.0).round() as i32,
            (lab.a / 8.0).round() as i32,
            (lab.b / 8.0).round() as i32,
        );
        let entry = buckets.entry(key).or_insert((0, 0.0, 0.0, 0.0));
        entry.0 += 1;
        entry.1 += lab.l;
        entry.2 += lab.a;
        entry.3 += lab.b;
    }

    let Some((_, (count, sl, sa, sb))) = buckets.into_iter().max_by_key(|(_, (c, _, _, _))| *c)
    else {
        return is_bg;
    };
    let seed_lab = Lab::new(sl / count as f64, sa / count as f64, sb / count as f64);

    // Count how many opaque border pixels fall within BG_FLOOD_DELTA_E of the seed color.
    let de_sq_thresh = BG_FLOOD_DELTA_E * BG_FLOOD_DELTA_E;
    let matching_border: Vec<usize> = opaque_border
        .iter()
        .filter(|&&(_, lab)| lab.delta_e76_sq(seed_lab) <= de_sq_thresh)
        .map(|&(idx, _)| idx)
        .collect();

    // Require the dominant color to cover at least 55% of opaque border pixels so full-bleed
    // two-tone scenes (e.g. half sky / half ocean) are not mistakenly stripped.
    if matching_border.len() * 100 < opaque_border.len() * 55 {
        return is_bg;
    }

    // Recompute exact mean Lab of matching border pixels for accurate flood-fill reference.
    let mut sum_l = 0.0;
    let mut sum_a = 0.0;
    let mut sum_b = 0.0;
    for &idx in &matching_border {
        let p = idx * 4;
        let lab = Lab::from_srgb(img.rgba[p], img.rgba[p + 1], img.rgba[p + 2]);
        sum_l += lab.l;
        sum_a += lab.a;
        sum_b += lab.b;
    }
    let m = matching_border.len() as f64;
    let bg_ref = Lab::new(sum_l / m, sum_a / m, sum_b / m);

    // 4-connected BFS flood-fill from all matching border seeds.
    let mut queue = VecDeque::with_capacity(matching_border.len() * 2);
    for idx in matching_border {
        if !is_bg[idx] {
            is_bg[idx] = true;
            queue.push_back(idx);
        }
    }

    while let Some(idx) = queue.pop_front() {
        let x = idx % w;
        let y = idx / w;
        let neighbors = [
            if x > 0 { Some(idx - 1) } else { None },
            if x + 1 < w { Some(idx + 1) } else { None },
            if y > 0 { Some(idx - w) } else { None },
            if y + 1 < h { Some(idx + w) } else { None },
        ];
        for nb in neighbors.into_iter().flatten() {
            if is_bg[nb] {
                continue;
            }
            let p = nb * 4;
            let lab = Lab::from_srgb(img.rgba[p], img.rgba[p + 1], img.rgba[p + 2]);
            if lab.delta_e76_sq(bg_ref) <= de_sq_thresh {
                is_bg[nb] = true;
                queue.push_back(nb);
            }
        }
    }

    is_bg
}

/// Edge-preserving foreground median/mode smoothing pass.
///
/// Eliminates JPEG compression ringing and single-pixel anti-aliasing fringes while
/// preserving crisp color boundaries and thin 1-2px foreground strokes.
pub fn smooth_foreground_rgba(img: &WorkingImage, is_bg: &[bool], smoothing: f64) -> Vec<u8> {
    let s = smoothing.clamp(0.0, 1.0);
    if s <= 0.05 {
        return img.rgba.clone();
    }

    let w = img.width;
    let h = img.height;
    let n = w * h;
    let mut current = img.rgba.clone();
    let mut labs: Vec<Lab> = (0..n)
        .map(|i| {
            let p = i * 4;
            Lab::from_srgb(current[p], current[p + 1], current[p + 2])
        })
        .collect();

    let passes = if s >= 0.85 { 2 } else { 1 };
    let edge_de = 16.0 + 18.0 * s;
    let edge_de_sq = edge_de * edge_de;

    let mut next_rgba = current.clone();
    let mut next_labs = labs.clone();

    let mut rs = [0u8; 9];
    let mut gs = [0u8; 9];
    let mut bs = [0u8; 9];

    let mut all_r = [0u8; 9];
    let mut all_g = [0u8; 9];
    let mut all_b = [0u8; 9];

    for _ in 0..passes {
        for y in 0..h {
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(h - 1);
            for x in 0..w {
                let idx = y * w + x;
                if is_bg[idx] {
                    continue;
                }
                let center_lab = labs[idx];
                let x0 = x.saturating_sub(1);
                let x1 = (x + 1).min(w - 1);

                let mut sim_cnt = 0usize;
                let mut all_cnt = 0usize;

                for ny in y0..=y1 {
                    for nx in x0..=x1 {
                        let nidx = ny * w + nx;
                        if is_bg[nidx] {
                            continue;
                        }
                        let np = nidx * 4;
                        let r = current[np];
                        let g = current[np + 1];
                        let b = current[np + 2];

                        all_r[all_cnt] = r;
                        all_g[all_cnt] = g;
                        all_b[all_cnt] = b;
                        all_cnt += 1;

                        if nidx == idx || center_lab.delta_e76_sq(labs[nidx]) <= edge_de_sq {
                            rs[sim_cnt] = r;
                            gs[sim_cnt] = g;
                            bs[sim_cnt] = b;
                            sim_cnt += 1;
                        }
                    }
                }

                let p = idx * 4;
                if sim_cnt >= 3 {
                    // Component-wise median of edge-compatible neighbors: removes ringing
                    // without ever blurring across sharp color borders.
                    rs[..sim_cnt].sort_unstable();
                    gs[..sim_cnt].sort_unstable();
                    bs[..sim_cnt].sort_unstable();
                    let mid = sim_cnt / 2;
                    next_rgba[p] = rs[mid];
                    next_rgba[p + 1] = gs[mid];
                    next_rgba[p + 2] = bs[mid];
                    next_labs[idx] = Lab::from_srgb(rs[mid], gs[mid], bs[mid]);
                } else if sim_cnt == 1 && all_cnt >= 5 {
                    // Completely isolated single-pixel outlier / AA fringe surrounded by
                    // foreground pixels of other colors -> snap to neighborhood median.
                    all_r[..all_cnt].sort_unstable();
                    all_g[..all_cnt].sort_unstable();
                    all_b[..all_cnt].sort_unstable();
                    let mid = all_cnt / 2;
                    next_rgba[p] = all_r[mid];
                    next_rgba[p + 1] = all_g[mid];
                    next_rgba[p + 2] = all_b[mid];
                    next_labs[idx] = Lab::from_srgb(all_r[mid], all_g[mid], all_b[mid]);
                } else {
                    // Thin 1-pixel stroke (sim_cnt == 2) or narrow corner -> preserve exact color.
                    next_rgba[p] = current[p];
                    next_rgba[p + 1] = current[p + 1];
                    next_rgba[p + 2] = current[p + 2];
                    next_labs[idx] = center_lab;
                }
            }
        }
        std::mem::swap(&mut current, &mut next_rgba);
        std::mem::swap(&mut labs, &mut next_labs);
    }

    current
}

#[derive(Debug, Clone, Copy)]
struct ColorBin {
    rgb: [u8; 3],
    lab: Lab,
    weight: usize,
}

/// Run full preprocessing + perceptual CIELAB k-means++ clustering + brand thread snapping.
pub fn quantize_image(
    rgba: &[u8],
    width: u32,
    height: u32,
    options: &AutoDigitizeOptions,
) -> TambourResult<QuantizedImage> {
    let working = downscale_rgba(rgba, width, height)?;
    let is_bg = detect_background_mask(&working, options.remove_background);
    let smoothed = smooth_foreground_rgba(&working, &is_bg, options.smoothing);

    let w = working.width;
    let h = working.height;
    let n = w * h;

    // Collect foreground bounding box & exact color histogram.
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut fg_count = 0usize;
    let mut hist: HashMap<[u8; 3], usize> = HashMap::new();

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            if is_bg[idx] {
                continue;
            }
            fg_count += 1;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);

            let p = idx * 4;
            let rgb = [smoothed[p], smoothed[p + 1], smoothed[p + 2]];
            *hist.entry(rgb).or_insert(0) += 1;
        }
    }

    if fg_count == 0 {
        return Err(TambourError::InvalidInput(
            "Image contains no visible foreground pixels after background removal".into(),
        ));
    }

    // If the image has thousands of subtle shades (e.g. photo), collapse exact RGB to 6-bit
    // per channel bins so k-means++ remains instantaneous in WASM while losing < 1 ΔE.
    let mut bins: Vec<ColorBin> = if hist.len() <= 4096 {
        hist.into_iter()
            .map(|(rgb, weight)| ColorBin {
                rgb,
                lab: Lab::from_srgb(rgb[0], rgb[1], rgb[2]),
                weight,
            })
            .collect()
    } else {
        let mut coarse: HashMap<[u8; 3], (usize, u64, u64, u64)> = HashMap::new();
        for (rgb, weight) in hist {
            let key = [rgb[0] >> 2, rgb[1] >> 2, rgb[2] >> 2];
            let e = coarse.entry(key).or_insert((0, 0, 0, 0));
            e.0 += weight;
            e.1 += u64::from(rgb[0]) * weight as u64;
            e.2 += u64::from(rgb[1]) * weight as u64;
            e.3 += u64::from(rgb[2]) * weight as u64;
        }
        coarse
            .into_values()
            .map(|(weight, sr, sg, sb)| {
                let r = (sr / weight as u64) as u8;
                let g = (sg / weight as u64) as u8;
                let b = (sb / weight as u64) as u8;
                ColorBin {
                    rgb: [r, g, b],
                    lab: Lab::from_srgb(r, g, b),
                    weight,
                }
            })
            .collect()
    };

    // Deterministic sort order so tie-breaks are 100% reproducible across platforms.
    bins.sort_by(|a, b| b.weight.cmp(&a.weight).then_with(|| a.rgb.cmp(&b.rgb)));

    let target_k = options.max_colors.clamp(2, 16).min(bins.len());

    // Deterministic weighted k-means++ seeding in CIELAB space.
    let mut centroids = seed_kmeans_plus_plus(&bins, target_k);
    let mut bin_assign = vec![0usize; bins.len()];

    // Lloyd refinement iterations.
    for _iter in 0..32 {
        let mut changed = false;
        for (bi, bin) in bins.iter().enumerate() {
            let best = nearest_centroid(bin.lab, &centroids);
            if bin_assign[bi] != best {
                bin_assign[bi] = best;
                changed = true;
            }
        }

        let k = centroids.len();
        let mut sum_l = vec![0.0f64; k];
        let mut sum_a = vec![0.0f64; k];
        let mut sum_b = vec![0.0f64; k];
        let mut sum_w = vec![0usize; k];

        for (bi, bin) in bins.iter().enumerate() {
            let c = bin_assign[bi];
            let wf = bin.weight as f64;
            sum_l[c] += bin.lab.l * wf;
            sum_a[c] += bin.lab.a * wf;
            sum_b[c] += bin.lab.b * wf;
            sum_w[c] += bin.weight;
        }

        let mut max_shift = 0.0f64;
        for c in 0..k {
            if sum_w[c] > 0 {
                let wf = sum_w[c] as f64;
                let new_c = Lab::new(sum_l[c] / wf, sum_a[c] / wf, sum_b[c] / wf);
                max_shift = max_shift.max(centroids[c].delta_e76(new_c));
                centroids[c] = new_c;
            }
        }

        if !changed && max_shift < 0.05 {
            break;
        }
    }

    // Drop empty clusters and merge near-duplicate clusters (ΔE2000 < 5.5).
    let (centroids, weights) = compact_and_merge_clusters(&bins, &centroids, 5.5);

    // Snap perceptual centroids to distinct physical spools in the chosen brand catalog.
    let snapped = snap_clusters_to_threads(options.brand, &centroids, &weights);

    // Assign every foreground pixel directly to its nearest centroid -> snapped thread label.
    let mut labels = vec![-1i32; n];
    for i in 0..n {
        if is_bg[i] {
            continue;
        }
        let p = i * 4;
        let lab = Lab::from_srgb(smoothed[p], smoothed[p + 1], smoothed[p + 2]);
        let ci = nearest_centroid(lab, &centroids);
        labels[i] = snapped.cluster_to_thread[ci] as i32;
    }

    Ok(QuantizedImage {
        width: w,
        height: h,
        labels,
        threads: snapped.threads,
        fg_bounds: (min_x, min_y, max_x, max_y),
    })
}

/// Deterministic weighted k-means++ initialization in CIELAB space.
///
/// Picks the highest-weight color first, then iteratively chooses the next seed maximizing
/// `weight^0.35 * min_dist_sq` (so distinct genuine color regions always get seeded while
/// single-pixel compression outliers do not steal a color slot). Stops early if every
/// remaining color bin is already within ΔE < 4.5 of an existing seed.
fn seed_kmeans_plus_plus(bins: &[ColorBin], target_k: usize) -> Vec<Lab> {
    let mut centroids = Vec::with_capacity(target_k);
    if bins.is_empty() {
        return centroids;
    }

    // First centroid: most frequent color bin (bins is already sorted by descending weight).
    centroids.push(bins[0].lab);
    let mut min_dist_sq: Vec<f64> = bins
        .iter()
        .map(|b| b.lab.delta_e76_sq(centroids[0]))
        .collect();

    const STOP_DE_SQ: f64 = 4.5 * 4.5;

    while centroids.len() < target_k {
        let mut best_idx = None;
        let mut best_score = 0.0f64;

        for (i, bin) in bins.iter().enumerate() {
            let d2 = min_dist_sq[i];
            if d2 <= STOP_DE_SQ {
                continue;
            }
            // Sublinear weight prevents 1px outlier noise from dominating while still allowing
            // vibrant small details (like a 3% golden sun or crimson stripe) to claim a cluster.
            let score = (bin.weight as f64).powf(0.35) * d2;
            if score > best_score {
                best_score = score;
                best_idx = Some(i);
            }
        }

        let Some(chosen) = best_idx else {
            break;
        };

        let new_c = bins[chosen].lab;
        centroids.push(new_c);
        for (i, bin) in bins.iter().enumerate() {
            let d2 = bin.lab.delta_e76_sq(new_c);
            if d2 < min_dist_sq[i] {
                min_dist_sq[i] = d2;
            }
        }
    }

    centroids
}

#[inline]
fn nearest_centroid(lab: Lab, centroids: &[Lab]) -> usize {
    let mut best_i = 0usize;
    let mut best_d2 = f64::INFINITY;
    for (i, &c) in centroids.iter().enumerate() {
        let d2 = lab.delta_e76_sq(c);
        if d2 < best_d2 {
            best_d2 = d2;
            best_i = i;
        }
    }
    best_i
}

fn compact_and_merge_clusters(
    bins: &[ColorBin],
    raw_centroids: &[Lab],
    merge_de2000: f64,
) -> (Vec<Lab>, Vec<usize>) {
    let k = raw_centroids.len();
    let mut sum_l = vec![0.0f64; k];
    let mut sum_a = vec![0.0f64; k];
    let mut sum_b = vec![0.0f64; k];
    let mut weights = vec![0usize; k];

    for bin in bins {
        let c = nearest_centroid(bin.lab, raw_centroids);
        let wf = bin.weight as f64;
        sum_l[c] += bin.lab.l * wf;
        sum_a[c] += bin.lab.a * wf;
        sum_b[c] += bin.lab.b * wf;
        weights[c] += bin.weight;
    }

    let mut centroids: Vec<Lab> = Vec::new();
    let mut c_weights: Vec<usize> = Vec::new();
    for c in 0..k {
        if weights[c] > 0 {
            let wf = weights[c] as f64;
            centroids.push(Lab::new(sum_l[c] / wf, sum_a[c] / wf, sum_b[c] / wf));
            c_weights.push(weights[c]);
        }
    }

    // Iteratively merge the closest pair if closer than `merge_de2000`.
    while centroids.len() > 1 {
        let mut best_pair = None;
        let mut best_de = merge_de2000;

        for i in 0..centroids.len() {
            for j in (i + 1)..centroids.len() {
                let de = centroids[i].delta_e2000(centroids[j]);
                if de < best_de {
                    best_de = de;
                    best_pair = Some((i, j));
                }
            }
        }

        let Some((i, j)) = best_pair else {
            break;
        };

        let wi = c_weights[i] as f64;
        let wj = c_weights[j] as f64;
        let wt = wi + wj;
        centroids[i] = Lab::new(
            (centroids[i].l * wi + centroids[j].l * wj) / wt,
            (centroids[i].a * wi + centroids[j].a * wj) / wt,
            (centroids[i].b * wi + centroids[j].b * wj) / wt,
        );
        c_weights[i] += c_weights[j];
        centroids.remove(j);
        c_weights.remove(j);
    }

    (centroids, c_weights)
}
