//! Running, Bean, Backstitch, Stem, Satin-Border, and Motif-Run stitch compiler.
//!
//! Implements all 6 `RunStyle` variants with authentic hand- and machine-embroidery cadences:
//! - `Single`: exact arc-length resampling preserving sharp corners
//! - `TripleBean`: 3-ply forward-back-forward heavy Sashiko / outline stitch
//! - `Backstitch`: overlapping 2-step hand-embroidery backstitch cadence
//! - `StemStitch`: angled braided botanical stem stitch of configurable `width_mm`
//! - `SatinBorder`: automatic left/right offset into a full `SatinRail` (including underlay,
//!   pull compensation, short-stitch corners, and auto-split!)
//! - `MotifRun`: delegates motif expansion to `tambour_lettering::expand_motif_run`

use tambour_model::{BezierPath, Point, RunStyle, SatinRail, StitchParams};

use crate::StitchRun;
use crate::poly::{
    clamp_stitch_lengths, clean_polyline, offset_centerline_rails, resample_polyline,
};
use crate::satin;

/// Compile any `ObjectGeometry::Run` into one or more continuous `StitchRun`s.
pub fn compile_run(
    path: &BezierPath,
    style: RunStyle,
    width_mm: f64,
    params: &StitchParams,
) -> Vec<StitchRun> {
    let min_stitch = params.min_stitch_mm.clamp(0.20, 3.0);
    let max_stitch = params.max_stitch_mm.clamp(min_stitch + 0.5, 12.1);
    let stitch_len = params
        .stitch_length_mm
        .clamp(min_stitch.max(0.6), max_stitch);

    if style == RunStyle::MotifRun {
        return compile_motif_run(path, width_mm, params, min_stitch, max_stitch);
    }

    let subpaths = path.flatten(0.10);
    if subpaths.is_empty() {
        return Vec::new();
    }

    let mut runs = Vec::new();
    for raw in subpaths {
        let cleaned = clean_polyline(&raw);
        if cleaned.len() < 2 {
            continue;
        }
        let is_closed = path.closed || cleaned[0].dist(*cleaned.last().unwrap()) < 0.25;

        match style {
            RunStyle::Single => {
                let pts = resample_polyline(&cleaned, stitch_len, true);
                let clamped = clamp_stitch_lengths(&pts, min_stitch, max_stitch);
                if clamped.len() >= 2 {
                    runs.push(StitchRun {
                        points: clamped,
                        is_underlay: false,
                        lock_start: params.lock_stitches,
                        lock_end: params.lock_stitches,
                    });
                }
            }
            RunStyle::TripleBean => {
                let pts = build_triple_bean(&cleaned, stitch_len, min_stitch, max_stitch);
                if pts.len() >= 2 {
                    runs.push(StitchRun {
                        points: pts,
                        is_underlay: false,
                        lock_start: params.lock_stitches,
                        lock_end: params.lock_stitches,
                    });
                }
            }
            RunStyle::Backstitch => {
                let pts = build_backstitch(&cleaned, stitch_len, min_stitch, max_stitch);
                if pts.len() >= 2 {
                    runs.push(StitchRun {
                        points: pts,
                        is_underlay: false,
                        lock_start: params.lock_stitches,
                        lock_end: params.lock_stitches,
                    });
                }
            }
            RunStyle::StemStitch => {
                let pts = build_stem_stitch(&cleaned, width_mm, stitch_len, min_stitch, max_stitch);
                if pts.len() >= 2 {
                    runs.push(StitchRun {
                        points: pts,
                        is_underlay: false,
                        lock_start: params.lock_stitches,
                        lock_end: params.lock_stitches,
                    });
                }
            }
            RunStyle::SatinBorder => {
                let mut border_runs = compile_satin_border(&cleaned, width_mm, is_closed, params);
                runs.append(&mut border_runs);
            }
            RunStyle::MotifRun => unreachable!(),
        }
    }

    runs
}

/// Authentic forward-back-forward 3-ply heavy bean stitch (used for Sashiko & bold outlines).
fn build_triple_bean(
    pts: &[Point],
    stitch_len: f64,
    min_stitch: f64,
    max_stitch: f64,
) -> Vec<Point> {
    let base = clamp_stitch_lengths(
        &resample_polyline(pts, stitch_len, true),
        min_stitch,
        max_stitch,
    );
    if base.len() < 2 {
        return base;
    }
    // For each segment a -> b, emit: a -> b (forward), b -> a (back), a -> b (forward).
    let mut out = Vec::with_capacity(base.len() * 3);
    out.push(base[0]);
    for w in base.windows(2) {
        let a = w[0];
        let b = w[1];
        if a.dist(b) < min_stitch {
            continue;
        }
        out.push(b);
        out.push(a);
        out.push(b);
    }
    out
}

/// Overlapping hand-embroidery backstitch cadence:
/// `p0 -> p1 -> p0 -> p2 -> p1 -> p3 -> p2 -> ... -> p_n`.
fn build_backstitch(
    pts: &[Point],
    stitch_len: f64,
    min_stitch: f64,
    max_stitch: f64,
) -> Vec<Point> {
    // Keep 2-step leap <= max_stitch while keeping single steps crisp.
    let step = (stitch_len * 0.72).clamp(min_stitch.max(0.75), max_stitch * 0.48);
    let base = clamp_stitch_lengths(
        &resample_polyline(pts, step, true),
        min_stitch,
        max_stitch * 0.49,
    );
    if base.len() < 2 {
        return base;
    }
    if base.len() == 2 {
        return vec![base[0], base[1], base[0], base[1]];
    }

    let mut out = Vec::with_capacity(base.len() * 2 + 2);
    out.push(base[0]);
    out.push(base[1]);
    out.push(base[0]);
    for i in 2..base.len() {
        out.push(base[i]);
        out.push(base[i - 1]);
    }
    out.push(*base.last().unwrap());
    clamp_stitch_lengths(&out, min_stitch, max_stitch)
}

/// Angled overlapping botanical stem stitch of width `width_mm`.
///
/// Advances by half-steps along the centerline while slanting each stitch from the right edge
/// at `s` to the left edge at `s + step`, creating a braided rope-like botanical stalk.
fn build_stem_stitch(
    pts: &[Point],
    width_mm: f64,
    stitch_len: f64,
    min_stitch: f64,
    max_stitch: f64,
) -> Vec<Point> {
    let hw = (width_mm * 0.5).clamp(0.25, 3.5);
    let half_step = (stitch_len * 0.5).clamp(min_stitch.max(0.55), (max_stitch * 0.42).min(2.2));
    let nodes = resample_polyline(pts, half_step, false);
    if nodes.len() < 3 {
        return clamp_stitch_lengths(&nodes, min_stitch, max_stitch);
    }

    // Compute smooth per-node normals.
    let n = nodes.len();
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let t = if i == 0 {
            nodes[1].sub(nodes[0]).normalize()
        } else if i + 1 == n {
            nodes[i].sub(nodes[i - 1]).normalize()
        } else {
            let t1 = nodes[i].sub(nodes[i - 1]).normalize();
            let t2 = nodes[i + 1].sub(nodes[i]).normalize();
            let sum = t1.add(t2);
            if sum.len_sq() < 1e-6 {
                t1
            } else {
                sum.normalize()
            }
        };
        normals.push(t.perp());
    }

    let edge_off = hw * 0.72;
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..(n - 2) {
        let a = nodes[i].sub(normals[i].scale(edge_off));
        let b = nodes[i + 2].add(normals[i + 2].scale(edge_off));
        out.push(a);
        out.push(b);
    }
    // Finish neatly on the final endpoint.
    let last_pt = *nodes.last().unwrap();
    if out.last().is_none_or(|p| p.dist(last_pt) >= min_stitch) {
        out.push(last_pt);
    }
    clamp_stitch_lengths(&out, min_stitch, max_stitch)
}

/// Convert a centerline path into left/right rails offset by `width_mm * 0.5` and compile
/// through the full Satin engine (used for merrowed patch borders & rings).
fn compile_satin_border(
    pts: &[Point],
    width_mm: f64,
    closed: bool,
    params: &StitchParams,
) -> Vec<StitchRun> {
    let half = (width_mm * 0.5).max(0.45);
    let Some((left_pts, right_pts)) = offset_centerline_rails(pts, half, closed) else {
        return Vec::new();
    };
    let rail = SatinRail {
        left: BezierPath::from_polyline(&left_pts, false),
        right: BezierPath::from_polyline(&right_pts, false),
        rungs: Vec::new(),
    };
    satin::compile_satin(&rail, params)
}

/// Delegate `RunStyle::MotifRun` expansion to `tambour_lettering::expand_motif_run` and stitch
/// every expanded motif polyline cleanly.
fn compile_motif_run(
    path: &BezierPath,
    width_mm: f64,
    params: &StitchParams,
    min_stitch: f64,
    max_stitch: f64,
) -> Vec<StitchRun> {
    let motif_id = params.motif_id.as_deref().unwrap_or("star_8");
    let spacing = params.stitch_length_mm.max(width_mm * 0.85).max(2.0);
    let motif_polylines =
        tambour_lettering::expand_motif_run(path, motif_id, spacing, width_mm.max(1.2));

    let stitch_step = params
        .stitch_length_mm
        .clamp(min_stitch.max(0.6), 2.5_f64.min(max_stitch));
    let mut runs: Vec<StitchRun> = Vec::new();

    for poly in motif_polylines {
        let res = resample_polyline(&poly, stitch_step, true);
        let clamped = clamp_stitch_lengths(&res, min_stitch, max_stitch);
        if clamped.len() < 2 {
            continue;
        }
        // Bridge very close consecutive motif strokes (< 2.0 mm) smoothly without jumping.
        if let Some(prev) = runs.last_mut()
            && let Some(&last_pt) = prev.points.last()
            && last_pt.dist(clamped[0]) < 2.0
        {
            if last_pt.dist(clamped[0]) < min_stitch {
                prev.points.extend(clamped.into_iter().skip(1));
            } else {
                prev.points.extend(clamped);
            }
            continue;
        }
        runs.push(StitchRun {
            points: clamped,
            is_underlay: false,
            lock_start: params.lock_stitches,
            lock_end: params.lock_stitches,
        });
    }

    runs
}
