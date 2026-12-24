//! Internal 2D curve, satin-rail, polygon, and transform helpers shared across
//! fonts, decorative motifs, and showcase compositions.

use std::f64::consts::PI;

use tambour_model::*;

/// Evaluate a quadratic Bézier curve at parameter `t` in `[0, 1]`.
#[inline]
pub fn eval_quad(p0: Point, p1: Point, p2: Point, t: f64) -> Point {
    let u = 1.0 - t;
    Point::new(
        u * u * p0.x + 2.0 * u * t * p1.x + t * t * p2.x,
        u * u * p0.y + 2.0 * u * t * p1.y + t * t * p2.y,
    )
}

/// Evaluate a cubic Bézier curve at parameter `t` in `[0, 1]`.
#[inline]
pub fn eval_cubic(p0: Point, p1: Point, p2: Point, p3: Point, t: f64) -> Point {
    let u = 1.0 - t;
    let uu = u * u;
    let tt = t * t;
    Point::new(
        uu * u * p0.x + 3.0 * uu * t * p1.x + 3.0 * u * tt * p2.x + tt * t * p3.x,
        uu * u * p0.y + 3.0 * uu * t * p1.y + 3.0 * u * tt * p2.y + tt * t * p3.y,
    )
}

/// Sample a quadratic Bézier curve into `steps + 1` points.
pub fn sample_quad(p0: Point, p1: Point, p2: Point, steps: usize) -> Vec<Point> {
    let n = steps.max(2);
    (0..=n)
        .map(|i| eval_quad(p0, p1, p2, i as f64 / n as f64))
        .collect()
}

/// Sample a cubic Bézier curve into `steps + 1` points.
pub fn sample_cubic(p0: Point, p1: Point, p2: Point, p3: Point, steps: usize) -> Vec<Point> {
    let n = steps.max(2);
    (0..=n)
        .map(|i| eval_cubic(p0, p1, p2, p3, i as f64 / n as f64))
        .collect()
}

/// Sample a smooth Catmull-Rom spline passing through all control points.
pub fn sample_catmull_rom(pts: &[Point], closed: bool, seg_steps: usize) -> Vec<Point> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    if pts.len() == 2 {
        return vec![pts[0], pts[1]];
    }
    let steps = seg_steps.max(2);
    let n = pts.len();
    let seg_count = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(seg_count * steps + 1);

    for i in 0..seg_count {
        let p0 = if closed {
            pts[(i + n - 1) % n]
        } else if i == 0 {
            pts[0].add(pts[0].sub(pts[1]))
        } else {
            pts[i - 1]
        };
        let p1 = pts[i];
        let p2 = pts[(i + 1) % n];
        let p3 = if closed {
            pts[(i + 2) % n]
        } else if i + 2 >= n {
            pts[n - 1].add(pts[n - 1].sub(pts[n - 2]))
        } else {
            pts[i + 2]
        };

        let start_j = if i == 0 { 0 } else { 1 };
        for j in start_j..=steps {
            let t = j as f64 / steps as f64;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * ((2.0 * p1.x)
                    + (-p0.x + p2.x) * t
                    + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                    + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
            let y = 0.5
                * ((2.0 * p1.y)
                    + (-p0.y + p2.y) * t
                    + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                    + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
            out.push(Point::new(x, y));
        }
    }
    out
}

/// Sample an elliptical arc from `start_rad` to `end_rad`.
pub fn sample_arc(
    center: Point,
    rx: f64,
    ry: f64,
    start_rad: f64,
    end_rad: f64,
    steps: usize,
) -> Vec<Point> {
    let n = steps.max(4);
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let a = start_rad + (end_rad - start_rad) * t;
            Point::new(center.x + rx * a.cos(), center.y + ry * a.sin())
        })
        .collect()
}

/// Remove consecutive near-duplicate points from a polyline.
pub fn dedupe_polyline(pts: &[Point], eps: f64) -> Vec<Point> {
    let eps_sq = eps * eps;
    let mut out = Vec::with_capacity(pts.len());
    for &p in pts {
        if !p.is_finite() {
            continue;
        }
        if out
            .last()
            .is_none_or(|prev: &Point| prev.dist_sq(p) > eps_sq)
        {
            out.push(p);
        }
    }
    out
}

/// Cumulative arc-length table for a polyline.
pub fn cumulative_lengths(pts: &[Point]) -> Vec<f64> {
    let mut lens = Vec::with_capacity(pts.len());
    let mut total = 0.0;
    for (i, &p) in pts.iter().enumerate() {
        if i > 0 {
            total += pts[i - 1].dist(p);
        }
        lens.push(total);
    }
    lens
}

/// Sample position and unit tangent along a polyline at arc distance `s`.
pub fn sample_polyline_at(pts: &[Point], cum: &[f64], s: f64) -> (Point, Point) {
    if pts.is_empty() {
        return (Point::new(0.0, 0.0), Point::new(1.0, 0.0));
    }
    if pts.len() == 1 {
        return (pts[0], Point::new(1.0, 0.0));
    }
    let total = *cum.last().unwrap_or(&0.0);
    if total <= 1e-9 {
        return (pts[0], Point::new(1.0, 0.0));
    }
    let clamped = s.clamp(0.0, total);
    let idx = match cum.binary_search_by(|v| v.total_cmp(&clamped)) {
        Ok(i) => i.min(pts.len() - 2),
        Err(i) => i.saturating_sub(1).min(pts.len() - 2),
    };
    let seg_start = cum[idx];
    let seg_len = (cum[idx + 1] - seg_start).max(1e-9);
    let t = ((clamped - seg_start) / seg_len).clamp(0.0, 1.0);
    let p = pts[idx].lerp(pts[idx + 1], t);
    let tan = pts[idx + 1].sub(pts[idx]).normalize();
    (p, tan)
}

/// Build a smooth, untwisted, variable-width satin column from a centerline and per-vertex widths.
///
/// Inner offsets are clamped against local curvature radius so left/right rails never fold
/// back on themselves around sharp bends, and explicit `SatinRung`s are emitted at regular
/// intervals so any satin compiler preserves crisp perpendicular stitch orientation.
pub fn tapered_satin_rail(centerline: &[Point], widths: &[f64], emit_rungs: bool) -> SatinRail {
    if centerline.len() < 2 {
        let p = centerline.first().copied().unwrap_or_default();
        let w = widths.first().copied().unwrap_or(2.0).max(0.6);
        return SatinRail::from_centerline(&[p, Point::new(p.x + 0.5, p.y)], w);
    }

    // Deduplicate near-coincident points while preserving paired widths.
    let mut pts = Vec::with_capacity(centerline.len());
    let mut ws = Vec::with_capacity(centerline.len());
    for (i, &p) in centerline.iter().enumerate() {
        if !p.is_finite() {
            continue;
        }
        let w = widths
            .get(i)
            .copied()
            .unwrap_or_else(|| widths.last().copied().unwrap_or(2.0))
            .clamp(0.4, 14.0);
        if pts.last().is_none_or(|prev: &Point| prev.dist_sq(p) > 1e-6) {
            pts.push(p);
            ws.push(w);
        }
    }
    if pts.len() < 2 {
        let p = centerline[0];
        return SatinRail::from_centerline(
            &[p, Point::new(p.x + 0.5, p.y)],
            widths.first().copied().unwrap_or(2.0).max(0.6),
        );
    }

    let n = pts.len();
    let mut left_pts = Vec::with_capacity(n);
    let mut right_pts = Vec::with_capacity(n);

    for i in 0..n {
        let half = (ws[i] * 0.5).max(0.25);
        let (normal, half_l, half_r) = if i == 0 {
            let tan = pts[1].sub(pts[0]).normalize();
            (tan.perp(), half, half)
        } else if i + 1 == n {
            let tan = pts[n - 1].sub(pts[n - 2]).normalize();
            (tan.perp(), half, half)
        } else {
            let v1 = pts[i].sub(pts[i - 1]);
            let v2 = pts[i + 1].sub(pts[i]);
            let d1 = v1.len().max(1e-6);
            let d2 = v2.len().max(1e-6);
            let t1 = v1.scale(1.0 / d1);
            let t2 = v2.scale(1.0 / d2);
            let avg = t1.add(t2);
            let tan = if avg.len_sq() < 1e-6 {
                t1
            } else {
                avg.normalize()
            };
            let norm = tan.perp();

            // Estimate local curvature to prevent inner rail folding.
            let cross = t1.cross(t2);
            let dot = t1.dot(t2).clamp(-1.0, 1.0);
            let angle = dot.acos();
            let seg = 0.5 * (d1 + d2);
            let max_inner = if angle > 0.05 {
                let approx_r = seg / angle;
                (approx_r * 0.82).max(0.35)
            } else {
                half
            };
            // cross > 0 means left turn (left rail is inner); cross < 0 means right rail is inner.
            if cross > 0.0 {
                (norm, half.min(max_inner), half)
            } else if cross < 0.0 {
                (norm, half, half.min(max_inner))
            } else {
                (norm, half, half)
            }
        };

        left_pts.push(pts[i].add(normal.scale(half_l)));
        right_pts.push(pts[i].sub(normal.scale(half_r)));
    }

    let mut rungs = Vec::new();
    if emit_rungs && n >= 3 {
        let cum = cumulative_lengths(&pts);
        let total = *cum.last().unwrap_or(&0.0);
        let rung_count = ((total / 4.5).round() as usize).clamp(1, 24);
        for k in 1..rung_count {
            let frac = k as f64 / rung_count as f64;
            let idx = ((frac * (n - 1) as f64).round() as usize).clamp(1, n - 2);
            rungs.push(SatinRung {
                left: left_pts[idx],
                right: right_pts[idx],
            });
        }
    }

    SatinRail {
        left: BezierPath::from_polyline(&left_pts, false),
        right: BezierPath::from_polyline(&right_pts, false),
        rungs,
    }
}

/// Build a constant-width smooth satin column with automatic curvature safety and rungs.
pub fn smooth_satin_rail(centerline: &[Point], width_mm: f64) -> SatinRail {
    let widths = vec![width_mm; centerline.len()];
    tapered_satin_rail(centerline, &widths, centerline.len() >= 5)
}

/// Build a closed circular satin ring as an open rail with slight seam overlap (no gap).
pub fn satin_ring(center: Point, radius: f64, width_mm: f64, segments: usize) -> SatinRail {
    satin_ellipse_ring(center, radius, radius, width_mm, segments)
}

/// Build an elliptical satin ring as an open rail with slight seam overlap.
pub fn satin_ellipse_ring(
    center: Point,
    rx: f64,
    ry: f64,
    width_mm: f64,
    segments: usize,
) -> SatinRail {
    let n = segments.max(24);
    let overlap = 0.04; // ~2.3 deg overlap to seal the satin join cleanly
    let pts = sample_arc(center, rx, ry, 0.0, 2.0 * PI + overlap, n);
    let half = (width_mm * 0.5).max(0.3);
    let mut left_pts = Vec::with_capacity(pts.len());
    let mut right_pts = Vec::with_capacity(pts.len());
    for i in 0..=n {
        let t = i as f64 / n as f64;
        let a = t * (2.0 * PI + overlap);
        let (sa, ca) = a.sin_cos();
        // Outward normal of ellipse (rx cos a, ry sin a) is proportional to (ry cos a, rx sin a).
        let out_n = Point::new(ry * ca, rx * sa).normalize();
        let c = Point::new(center.x + rx * ca, center.y + ry * sa);
        let inner_h = half.min(rx.min(ry) * 0.8);
        left_pts.push(c.sub(out_n.scale(inner_h)));
        right_pts.push(c.add(out_n.scale(half)));
    }
    let mut rungs = Vec::new();
    let step = (n / 12).max(2);
    for i in (step..n).step_by(step) {
        rungs.push(SatinRung {
            left: left_pts[i],
            right: right_pts[i],
        });
    }
    SatinRail {
        left: BezierPath::from_polyline(&left_pts, false),
        right: BezierPath::from_polyline(&right_pts, false),
        rungs,
    }
}

/// Build an elliptical or circular satin arc from `start_rad` to `end_rad`.
pub fn satin_arc(
    center: Point,
    rx: f64,
    ry: f64,
    start_rad: f64,
    end_rad: f64,
    width_mm: f64,
    segments: usize,
) -> SatinRail {
    let pts = sample_arc(center, rx, ry, start_rad, end_rad, segments.max(8));
    smooth_satin_rail(&pts, width_mm)
}

/// Build a tapered botanical petal or leaf satin column from `base` to `tip`.
///
/// `bulge` bends the centerline perpendicular to the base→tip axis; `max_width` is the
/// widest belly of the leaf (~48% along its length), tapering gracefully to pointed ends.
pub fn petal_rail(base: Point, tip: Point, max_width: f64, bulge: f64) -> SatinRail {
    let dir = tip.sub(base);
    let len = dir.len().max(0.5);
    let perp = dir.normalize().perp();
    let mid = base.lerp(tip, 0.5).add(perp.scale(bulge));
    let steps = ((len / 1.0).ceil() as usize).clamp(8, 22);
    let mut pts = Vec::with_capacity(steps + 1);
    let mut widths = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        pts.push(eval_quad(base, mid, tip, t));
        // Asymmetric botanical leaf profile: swells quickly, tapers finely to tip.
        let envelope = (PI * t.powf(0.85)).sin().max(0.0);
        widths.push((max_width * envelope).max(0.55));
    }
    tapered_satin_rail(&pts, &widths, true)
}

/// Build a diamond/teardrop tapered satin ray from `base` to `tip` (ideal for stars/florets).
pub fn diamond_ray_rail(
    base: Point,
    tip: Point,
    base_width: f64,
    mid_width: f64,
    peak_t: f64,
) -> SatinRail {
    let steps = 10;
    let mut pts = Vec::with_capacity(steps + 1);
    let mut widths = Vec::with_capacity(steps + 1);
    let pt = peak_t.clamp(0.15, 0.85);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        pts.push(base.lerp(tip, t));
        let w = if t <= pt {
            let u = t / pt;
            base_width + (mid_width - base_width) * u
        } else {
            let u = (t - pt) / (1.0 - pt);
            mid_width * (1.0 - u)
        };
        widths.push(w.max(0.5));
    }
    tapered_satin_rail(&pts, &widths, false)
}

/// Closed rounded rectangle path centered at `center`.
pub fn rounded_rect_path(center: Point, width: f64, height: f64, radius: f64) -> BezierPath {
    let hw = width * 0.5;
    let hh = height * 0.5;
    let r = radius.min(hw * 0.95).min(hh * 0.95).max(0.1);
    let mut pts = Vec::with_capacity(36);
    let corners = [
        (center.x + hw - r, center.y - hh + r, -0.5 * PI, 0.0),
        (center.x + hw - r, center.y + hh - r, 0.0, 0.5 * PI),
        (center.x - hw + r, center.y + hh - r, 0.5 * PI, PI),
        (center.x - hw + r, center.y - hh + r, PI, 1.5 * PI),
    ];
    for (cx, cy, a0, a1) in corners {
        let arc = sample_arc(Point::new(cx, cy), r, r, a0, a1, 6);
        pts.extend(arc);
    }
    BezierPath::from_polyline(&dedupe_polyline(&pts, 0.02), true)
}

/// Closed regular polygon path centered at `center`.
pub fn regular_polygon_path(center: Point, radius: f64, sides: usize, rot_rad: f64) -> BezierPath {
    let n = sides.max(3);
    let pts: Vec<Point> = (0..n)
        .map(|i| {
            let a = rot_rad + 2.0 * PI * (i as f64) / (n as f64);
            Point::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    BezierPath::from_polyline(&pts, true)
}

/// Closed smooth Catmull-Rom blob/silhouette path.
pub fn smooth_closed_path(ctrl_pts: &[Point], seg_steps: usize) -> BezierPath {
    let pts = sample_catmull_rom(ctrl_pts, true, seg_steps);
    BezierPath::from_polyline(&dedupe_polyline(&pts, 0.03), true)
}

/// Transform a single point by scale, rotation (radians), then translation to `origin`.
#[inline]
pub fn xform_pt(p: Point, origin: Point, scale: f64, rot_rad: f64) -> Point {
    p.scale(scale).rotate(rot_rad).add(origin)
}

/// Transform a `BezierPath` by scale, rotation (radians), then translation to `origin`.
pub fn xform_path(path: &BezierPath, origin: Point, scale: f64, rot_rad: f64) -> BezierPath {
    let f = |p: Point| xform_pt(p, origin, scale, rot_rad);
    BezierPath {
        closed: path.closed,
        segments: path
            .segments
            .iter()
            .map(|&seg| match seg {
                PathSegment::MoveTo { to } => PathSegment::MoveTo { to: f(to) },
                PathSegment::LineTo { to } => PathSegment::LineTo { to: f(to) },
                PathSegment::QuadTo { ctrl, to } => PathSegment::QuadTo {
                    ctrl: f(ctrl),
                    to: f(to),
                },
                PathSegment::CubicTo { ctrl1, ctrl2, to } => PathSegment::CubicTo {
                    ctrl1: f(ctrl1),
                    ctrl2: f(ctrl2),
                    to: f(to),
                },
                PathSegment::Close => PathSegment::Close,
            })
            .collect(),
    }
}

/// Transform a `SatinRail` by scale, rotation (radians), then translation to `origin`.
pub fn xform_rail(rail: &SatinRail, origin: Point, scale: f64, rot_rad: f64) -> SatinRail {
    SatinRail {
        left: xform_path(&rail.left, origin, scale, rot_rad),
        right: xform_path(&rail.right, origin, scale, rot_rad),
        rungs: rail
            .rungs
            .iter()
            .map(|r| SatinRung {
                left: xform_pt(r.left, origin, scale, rot_rad),
                right: xform_pt(r.right, origin, scale, rot_rad),
            })
            .collect(),
    }
}

/// Convenience builder for a `Satin` stitch object.
pub fn satin_obj(
    id: impl Into<String>,
    name: impl Into<String>,
    thread_id: impl Into<String>,
    rail: SatinRail,
    params: StitchParams,
) -> StitchObject {
    StitchObject {
        id: id.into(),
        name: name.into(),
        thread_id: thread_id.into(),
        visible: true,
        locked: false,
        group: None,
        geometry: ObjectGeometry::Satin { rail },
        params,
    }
}

/// Convenience builder for a `Fill` stitch object.
pub fn fill_obj(
    id: impl Into<String>,
    name: impl Into<String>,
    thread_id: impl Into<String>,
    outer: BezierPath,
    holes: Vec<BezierPath>,
    pattern: FillPattern,
    params: StitchParams,
) -> StitchObject {
    StitchObject {
        id: id.into(),
        name: name.into(),
        thread_id: thread_id.into(),
        visible: true,
        locked: false,
        group: None,
        geometry: ObjectGeometry::Fill {
            outer,
            holes,
            pattern,
        },
        params,
    }
}

/// Convenience builder for a `Run` stitch object.
pub fn run_obj(
    id: impl Into<String>,
    name: impl Into<String>,
    thread_id: impl Into<String>,
    path: BezierPath,
    style: RunStyle,
    width_mm: f64,
    params: StitchParams,
) -> StitchObject {
    StitchObject {
        id: id.into(),
        name: name.into(),
        thread_id: thread_id.into(),
        visible: true,
        locked: false,
        group: None,
        geometry: ObjectGeometry::Run {
            path,
            style,
            width_mm,
        },
        params,
    }
}

/// Convenience builder for a `Text` stitch object.
#[allow(clippy::too_many_arguments)]
pub fn text_obj(
    id: impl Into<String>,
    name: impl Into<String>,
    thread_id: impl Into<String>,
    text: impl Into<String>,
    font_id: impl Into<String>,
    height_mm: f64,
    letter_spacing_mm: f64,
    envelope: TextEnvelope,
    origin: Point,
    rotation_deg: f64,
    stitch_mode: TextStitchMode,
    params: StitchParams,
) -> StitchObject {
    StitchObject {
        id: id.into(),
        name: name.into(),
        thread_id: thread_id.into(),
        visible: true,
        locked: false,
        group: None,
        geometry: ObjectGeometry::Text {
            text: text.into(),
            font_id: font_id.into(),
            height_mm,
            letter_spacing_mm,
            envelope,
            origin,
            rotation_deg,
            stitch_mode,
        },
        params,
    }
}

/// Convenience builder for a `Motif` stitch object.
#[allow(clippy::too_many_arguments)]
pub fn motif_obj(
    id: impl Into<String>,
    name: impl Into<String>,
    thread_id: impl Into<String>,
    motif_id: impl Into<String>,
    origin: Point,
    scale: f64,
    rotation_deg: f64,
    params: StitchParams,
) -> StitchObject {
    StitchObject {
        id: id.into(),
        name: name.into(),
        thread_id: thread_id.into(),
        visible: true,
        locked: false,
        group: None,
        geometry: ObjectGeometry::Motif {
            motif_id: motif_id.into(),
            origin,
            scale,
            rotation_deg,
        },
        params,
    }
}
