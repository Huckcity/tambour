//! True 2-rail Bézier satin column compiler.
//!
//! Features:
//! - Automatic rail orientation detection (reverses misaligned right rails)
//! - Explicit `SatinRung` anchor synchronization with monotonic clamping
//! - Outward pull compensation along each stitch chord
//! - Short-stitch corner thinning on tight inner curves (25–35% alternating inset)
//! - Staggered Auto-Split Satin for wide spans (`auto_split_mm`)
//! - Strict `[min_stitch_mm, max_stitch_mm]` clamping and crisp end caps

use std::cmp::Ordering;
use tambour_model::{Point, SatinRail, StitchParams};

use crate::StitchRun;
use crate::poly::{
    clamp_stitch_lengths, clean_polyline, cumulative_lengths, project_onto_polyline,
    sample_polyline_at, segment_intersection,
};
use crate::underlay;

/// Flattened, orientation-aligned, and rung-synchronized left/right satin rails.
#[derive(Debug, Clone)]
pub struct SyncedRails {
    pub left: Vec<Point>,
    pub left_cum: Vec<f64>,
    pub right: Vec<Point>,
    pub right_cum: Vec<f64>,
    /// Monotonically increasing `(s_left, s_right)` anchor pairs from `(0, 0)` to `(len_l, len_r)`.
    pub anchors: Vec<(f64, f64)>,
    /// True if both rails form closed rings (e.g. a circular satin border).
    pub is_closed: bool,
}

impl SyncedRails {
    pub fn left_len(&self) -> f64 {
        *self.left_cum.last().unwrap_or(&0.0)
    }

    pub fn right_len(&self) -> f64 {
        *self.right_cum.last().unwrap_or(&0.0)
    }

    /// Sample a pair of synchronized points `(left_pt, right_pt)` at normalized progress `u in [0, 1]`
    /// along the full column (respecting rung anchors).
    pub fn sample_pair_at_fraction(&self, u: f64) -> (Point, Point) {
        let u = u.clamp(0.0, 1.0);
        let spans = self.anchors.len().saturating_sub(1);
        if spans == 0 {
            return (
                self.left.first().copied().unwrap_or_default(),
                self.right.first().copied().unwrap_or_default(),
            );
        }
        // Parameterize by cumulative max-arc-length across anchor spans.
        let mut span_lens = Vec::with_capacity(spans);
        let mut total_s = 0.0;
        for w in self.anchors.windows(2) {
            let dl = (w[1].0 - w[0].0).max(0.0);
            let dr = (w[1].1 - w[0].1).max(0.0);
            let ds = dl.max(dr);
            span_lens.push(ds);
            total_s += ds;
        }
        if total_s <= 1e-6 {
            return (self.left[0], self.right[0]);
        }
        let target = u * total_s;
        let mut acc = 0.0;
        for (i, &ds) in span_lens.iter().enumerate() {
            if acc + ds >= target || i + 1 == spans {
                let local = if ds > 1e-9 {
                    ((target - acc) / ds).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (sl0, sr0) = self.anchors[i];
                let (sl1, sr1) = self.anchors[i + 1];
                let pl = sample_polyline_at(&self.left, &self.left_cum, sl0 + local * (sl1 - sl0));
                let pr =
                    sample_polyline_at(&self.right, &self.right_cum, sr0 + local * (sr1 - sr0));
                return (pl, pr);
            }
            acc += ds;
        }
        (*self.left.last().unwrap(), *self.right.last().unwrap())
    }

    /// Approximate average column width in mm.
    pub fn average_width(&self) -> f64 {
        let samples = 12usize;
        let mut sum = 0.0;
        for i in 0..=samples {
            let (l, r) = self.sample_pair_at_fraction(i as f64 / samples as f64);
            sum += l.dist(r);
        }
        sum / (samples + 1) as f64
    }
}

/// Flatten, orient, and synchronize a `SatinRail` (including explicit `SatinRung` pairs).
pub fn sync_satin_rails(rail: &SatinRail) -> Option<SyncedRails> {
    let left_raw: Vec<Point> = rail.left.flatten(0.12).into_iter().flatten().collect();
    let right_raw: Vec<Point> = rail.right.flatten(0.12).into_iter().flatten().collect();

    let left = clean_polyline(&left_raw);
    let mut right = clean_polyline(&right_raw);

    if left.len() < 2 || right.len() < 2 {
        return None;
    }

    let left_cum = cumulative_lengths(&left);
    let mut right_cum = cumulative_lengths(&right);
    let len_l = *left_cum.last().unwrap_or(&0.0);
    let len_r = *right_cum.last().unwrap_or(&0.0);
    if len_l <= 1e-4 || len_r <= 1e-4 {
        return None;
    }

    let is_closed = (rail.left.closed || left[0].dist(*left.last().unwrap()) < 0.35)
        && (rail.right.closed || right[0].dist(*right.last().unwrap()) < 0.35);

    // Detect reversed right rail using rungs (if >= 2) or multi-point chord alignment.
    let should_reverse = detect_reversed_right_rail(&left, &left_cum, &right, &right_cum, rail);
    if should_reverse {
        right.reverse();
        right_cum = cumulative_lengths(&right);
    }

    // Build monotonic anchor list from explicit rungs.
    let mut raw_anchors: Vec<(f64, f64)> = Vec::with_capacity(rail.rungs.len() + 2);
    for rung in &rail.rungs {
        let (sl_a, _, dl_a) = project_onto_polyline(rung.left, &left, &left_cum);
        let (sr_a, _, dr_a) = project_onto_polyline(rung.right, &right, &right_cum);

        // Also check swapped rung endpoints in case the user drew a rung right-to-left.
        let (sl_b, _, dl_b) = project_onto_polyline(rung.right, &left, &left_cum);
        let (sr_b, _, dr_b) = project_onto_polyline(rung.left, &right, &right_cum);

        let (sl, sr) = if dl_a + dr_a <= dl_b + dr_b {
            (sl_a, sr_a)
        } else {
            (sl_b, sr_b)
        };
        if sl > 0.05 && sl < len_l - 0.05 && sr > 0.05 && sr < len_r - 0.05 {
            raw_anchors.push((sl, sr));
        }
    }

    raw_anchors.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));

    let mut anchors = Vec::with_capacity(raw_anchors.len() + 2);
    anchors.push((0.0, 0.0));
    for (sl, sr) in raw_anchors {
        let &(prev_l, prev_r) = anchors.last().unwrap();
        if sl > prev_l + 0.08 && sr > prev_r + 0.08 && sl < len_l - 0.08 && sr < len_r - 0.08 {
            anchors.push((sl, sr));
        }
    }
    anchors.push((len_l, len_r));

    Some(SyncedRails {
        left,
        left_cum,
        right,
        right_cum,
        anchors,
        is_closed,
    })
}

fn detect_reversed_right_rail(
    left: &[Point],
    left_cum: &[f64],
    right: &[Point],
    right_cum: &[f64],
    rail: &SatinRail,
) -> bool {
    let len_l = *left_cum.last().unwrap_or(&0.0);
    let len_r = *right_cum.last().unwrap_or(&0.0);

    // If we have at least 2 rungs, test monotonic correlation along the two rails.
    if rail.rungs.len() >= 2 {
        let mut pairs = Vec::with_capacity(rail.rungs.len());
        for rung in &rail.rungs {
            let (sl_a, _, dl_a) = project_onto_polyline(rung.left, left, left_cum);
            let (sr_a, _, dr_a) = project_onto_polyline(rung.right, right, right_cum);
            let (sl_b, _, dl_b) = project_onto_polyline(rung.right, left, left_cum);
            let (sr_b, _, dr_b) = project_onto_polyline(rung.left, right, right_cum);
            if dl_a + dr_a <= dl_b + dr_b {
                pairs.push((sl_a, sr_a));
            } else {
                pairs.push((sl_b, sr_b));
            }
        }
        pairs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
        let mut inversions = 0i32;
        let mut concordant = 0i32;
        for w in pairs.windows(2) {
            if w[1].0 > w[0].0 + 0.05 {
                if w[1].1 < w[0].1 - 0.05 {
                    inversions += 1;
                } else if w[1].1 > w[0].1 + 0.05 {
                    concordant += 1;
                }
            }
        }
        if inversions > concordant {
            return true;
        }
        if concordant > inversions {
            return false;
        }
    }

    // Compare total chord lengths at 5 sample positions forward vs reversed.
    let fracs = [0.0, 0.25, 0.5, 0.75, 1.0];
    let mut cost_fwd = 0.0;
    let mut cost_rev = 0.0;
    for &t in &fracs {
        let pl = sample_polyline_at(left, left_cum, t * len_l);
        let pr_fwd = sample_polyline_at(right, right_cum, t * len_r);
        let pr_rev = sample_polyline_at(right, right_cum, (1.0 - t) * len_r);
        cost_fwd += pl.dist(pr_fwd);
        cost_rev += pl.dist(pr_rev);
    }

    if cost_rev + 1e-4 < cost_fwd {
        return true;
    }

    // Check if end chords cross (twisted ribbon) when forward cost is near-tied.
    let l0 = left[0];
    let l1 = *left.last().unwrap();
    let r0 = right[0];
    let r1 = *right.last().unwrap();
    if l0.dist(l1) > 0.5 && r0.dist(r1) > 0.5 {
        let fwd_crosses = segment_intersection(l0, r0, l1, r1).is_some();
        let rev_crosses = segment_intersection(l0, r1, l1, r0).is_some();
        if fwd_crosses && !rev_crosses && cost_rev <= cost_fwd * 1.15 {
            return true;
        }
    }

    false
}

/// Compile a full `SatinRail` (underlay passes + top satin stitches).
pub fn compile_satin(rail: &SatinRail, params: &StitchParams) -> Vec<StitchRun> {
    let Some(synced) = sync_satin_rails(rail) else {
        return Vec::new();
    };

    let mut runs = underlay::compile_satin_underlay(&synced, params);

    // Orient top satin to start near where underlay finished to avoid unnecessary jumps.
    let mut top = compile_satin_top_from_synced(&synced, params);
    if let (Some(last_u), Some(first_top)) = (
        runs.last().and_then(|r| r.points.last().copied()),
        top.first_mut(),
    ) && first_top.points.len() >= 2
    {
        let d_start = last_u.dist(first_top.points[0]);
        let d_end = last_u.dist(*first_top.points.last().unwrap());
        if d_end + 1.0 < d_start {
            first_top.points.reverse();
        }
    }
    runs.extend(top);
    runs
}

/// Compile only the top satin stitch layer from an already-synchronized rail pair.
pub fn compile_satin_top_from_synced(
    synced: &SyncedRails,
    params: &StitchParams,
) -> Vec<StitchRun> {
    let density = params.density_mm.clamp(0.20, 4.0);
    let min_stitch = params.min_stitch_mm.clamp(0.15, 3.0);
    let max_stitch = params.max_stitch_mm.clamp(min_stitch + 0.5, 12.1);
    let pull_comp = params.pull_comp_mm.clamp(0.0, 2.0);
    let split_limit = if params.auto_split_mm > 0.0 {
        params.auto_split_mm.clamp(1.5, max_stitch)
    } else {
        max_stitch
    };

    // Sample synchronized chords across every anchor span.
    let mut chords: Vec<(Point, Point)> = Vec::new();
    let num_spans = synced.anchors.len().saturating_sub(1);
    for span_idx in 0..num_spans {
        let (sl0, sr0) = synced.anchors[span_idx];
        let (sl1, sr1) = synced.anchors[span_idx + 1];
        let dl = (sl1 - sl0).max(0.0);
        let dr = (sr1 - sr0).max(0.0);
        let ds = dl.max(dr);
        if ds <= 1e-5 {
            continue;
        }
        let steps = (ds / density).ceil().max(1.0) as usize;
        let k_start = usize::from(span_idx > 0);
        for k in k_start..=steps {
            let u = k as f64 / steps as f64;
            let pl = sample_polyline_at(&synced.left, &synced.left_cum, sl0 + u * dl);
            let pr = sample_polyline_at(&synced.right, &synced.right_cum, sr0 + u * dr);
            chords.push(apply_pull_comp(pl, pr, pull_comp));
        }
    }

    if chords.len() < 2 {
        return Vec::new();
    }

    let mut raw_pts: Vec<Point> = Vec::with_capacity(chords.len() + 4);

    // Square start cap on open columns so the column opens cleanly across full width.
    if !synced.is_closed {
        let (l0, r0) = chords[0];
        if l0.dist(r0) >= min_stitch {
            raw_pts.push(l0);
            push_chord_with_split(&mut raw_pts, l0, r0, 0, split_limit, min_stitch);
        } else {
            raw_pts.push(l0.lerp(r0, 0.5));
        }
    } else {
        raw_pts.push(chords[0].0);
    }

    // Track alternating short-stitch cadence on inner bends.
    let mut left_short_counter = 0usize;
    let mut right_short_counter = 0usize;

    // Emit zig-zag alternating left/right drops so crossing pitch equals `density_mm`
    // while same-rail needle drops sit `2 * density_mm` apart (preventing fabric perforation).
    for k in 1..chords.len() {
        let (prev_l, prev_r) = chords[k - 1];
        let (cur_l, cur_r) = chords[k];
        let adv_l = cur_l.dist(prev_l);
        let adv_r = cur_r.dist(prev_r);
        let width = cur_l.dist(cur_r);

        // Alternate landing rail: odd k lands on left when open (since start cap ended on right),
        // or odd k lands on right when closed (since closed started on left).
        let on_left = if synced.is_closed {
            k.is_multiple_of(2)
        } else {
            !k.is_multiple_of(2)
        };

        let mut target = if on_left { cur_l } else { cur_r };

        // Short-stitch corner thinning on compressed inside rails.
        if params.short_stitch_corners && width >= min_stitch * 2.2 {
            let tight_limit = (0.5 * density).max(min_stitch * 0.95);
            if on_left {
                let compressed =
                    adv_l < 0.5 * density || (adv_l < tight_limit && adv_l < adv_r * 0.85);
                if compressed {
                    left_short_counter += 1;
                    let inset =
                        short_stitch_inset(adv_l, adv_r.max(density), density, left_short_counter);
                    if inset > 0.0 {
                        target = cur_l.lerp(cur_r, inset);
                    }
                } else {
                    left_short_counter = 0;
                }
            } else {
                let compressed =
                    adv_r < 0.5 * density || (adv_r < tight_limit && adv_r < adv_l * 0.85);
                if compressed {
                    right_short_counter += 1;
                    let inset =
                        short_stitch_inset(adv_r, adv_l.max(density), density, right_short_counter);
                    if inset > 0.0 {
                        target = cur_r.lerp(cur_l, inset);
                    }
                } else {
                    right_short_counter = 0;
                }
            }
        }

        let prev_pt = *raw_pts.last().unwrap();
        push_chord_with_split(&mut raw_pts, prev_pt, target, k, split_limit, min_stitch);
    }

    // Square end cap on open columns to finish evenly across full width.
    if !synced.is_closed {
        let (ln, rn) = *chords.last().unwrap();
        let last_pt = *raw_pts.last().unwrap();
        let end_target = if last_pt.dist(ln) < last_pt.dist(rn) {
            rn
        } else {
            ln
        };
        if last_pt.dist(end_target) >= min_stitch {
            push_chord_with_split(
                &mut raw_pts,
                last_pt,
                end_target,
                chords.len(),
                split_limit,
                min_stitch,
            );
        }
    }

    let clamped = clamp_stitch_lengths(&raw_pts, min_stitch, max_stitch);
    if clamped.len() < 2 {
        return Vec::new();
    }

    vec![StitchRun {
        points: clamped,
        is_underlay: false,
        lock_start: params.lock_stitches,
        lock_end: params.lock_stitches,
    }]
}

/// Apply outward pull compensation along a satin stitch chord.
fn apply_pull_comp(p_left: Point, p_right: Point, pull_comp_mm: f64) -> (Point, Point) {
    if pull_comp_mm <= 1e-6 {
        return (p_left, p_right);
    }
    let vec = p_right.sub(p_left);
    let len = vec.len();
    if len <= 1e-5 {
        return (p_left, p_right);
    }
    let dir = vec.scale(1.0 / len);
    (
        p_left.sub(dir.scale(pull_comp_mm)),
        p_right.add(dir.scale(pull_comp_mm)),
    )
}

/// Compute short-stitch inset fraction (`0.0` on full-reach stitches, `0.25..0.35` on alternating
/// shortened inner-corner stitches, or 3-step fan on severe inner pivots).
fn short_stitch_inset(adv_inner: f64, adv_outer: f64, density: f64, counter: usize) -> f64 {
    let ratio = (1.0 - adv_inner / adv_outer.max(1e-4)).clamp(0.0, 1.0);
    let base_inset = 0.25 + 0.10 * ratio; // 25%–35%
    if adv_inner < 0.25 * density {
        // Severe corner pivot: 3-stitch fan (full, ~32%, ~48%) prevents inner knots.
        match counter % 3 {
            1 => base_inset,
            2 => (base_inset * 1.4).min(0.48),
            _ => 0.0,
        }
    } else if counter % 2 == 1 {
        base_inset
    } else {
        0.0
    }
}

/// Push `target` onto `out`, inserting staggered Auto-Split needle penetrations whenever
/// `dist(prev, target) > split_limit`.
fn push_chord_with_split(
    out: &mut Vec<Point>,
    prev: Point,
    target: Point,
    row_idx: usize,
    split_limit: f64,
    min_stitch: f64,
) {
    let span = prev.dist(target);
    if span < 1e-5 {
        return;
    }
    if span <= split_limit {
        out.push(target);
        return;
    }

    let segs = (span / split_limit).ceil().max(2.0) as usize;
    // Golden-ratio stagger produces a smooth organic sheen with no visible center seam.
    let phase = ((row_idx as f64 * 0.381_966_011) % 1.0) - 0.5;
    let max_t_step = (split_limit / span).min(1.0);
    let min_t_step = (min_stitch / span).min(0.45 / segs as f64);

    let mut prev_t = 0.0;
    for j in 1..segs {
        let base_t = j as f64 / segs as f64;
        let remaining_segs = (segs - j) as f64;
        let jitter = phase * (0.34 / segs as f64);
        let lo = (prev_t + min_t_step).max(1.0 - remaining_segs * max_t_step);
        let hi = (prev_t + max_t_step).min(1.0 - remaining_segs * min_t_step);
        let t = (base_t + jitter).clamp(lo.min(hi), lo.max(hi));
        out.push(prev.lerp(target, t));
        prev_t = t;
    }
    out.push(target);
}
