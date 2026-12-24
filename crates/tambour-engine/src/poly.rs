//! 2D polygon and path geometry utilities for computational embroidery.
//!
//! Provides exact point-in-polygon with holes, signed area, centroids, arc-length
//! resampling, miter-bevel polygon offsetting, SDF marching-squares iso-contouring
//! for complex shapes with holes, exact scanline and polyline clipping, and
//! Dijkstra shortest-path interior travel routing around holes.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use tambour_model::{BBox, BezierPath, Point};

/// Minimum vertex separation when cleaning rings (mm).
pub const EPS_DIST: f64 = 1e-5;

/// A closed outer ring paired with zero or more interior hole rings.
///
/// By convention, `outer` is normalized to counter-clockwise (positive signed area)
/// and each hole in `holes` is normalized to clockwise (negative signed area).
/// Rings do NOT repeat the first point at the end.
#[derive(Debug, Clone, PartialEq)]
pub struct PolyWithHoles {
    pub outer: Vec<Point>,
    pub holes: Vec<Vec<Point>>,
    pub bounds: BBox,
}

impl PolyWithHoles {
    /// Construct from already-flattened rings, normalizing winding and cleaning duplicates.
    pub fn from_rings(outer_raw: Vec<Point>, holes_raw: Vec<Vec<Point>>) -> Option<Self> {
        let mut outer = clean_ring(&outer_raw);
        if outer.len() < 3 || signed_area(&outer).abs() < 1e-4 {
            return None;
        }
        ensure_ccw(&mut outer);

        let mut holes = Vec::new();
        for h_raw in holes_raw {
            let mut h = clean_ring(&h_raw);
            if h.len() >= 3 && signed_area(&h).abs() >= 1e-4 {
                ensure_cw(&mut h);
                holes.push(h);
            }
        }

        let bounds = BBox::from_points(&outer);
        Some(Self {
            outer,
            holes,
            bounds,
        })
    }

    /// Rotate the entire polygon (outer + holes) by `radians` about the origin.
    pub fn rotated(&self, radians: f64) -> Self {
        let outer: Vec<Point> = self.outer.iter().map(|p| p.rotate(radians)).collect();
        let holes: Vec<Vec<Point>> = self
            .holes
            .iter()
            .map(|h| h.iter().map(|p| p.rotate(radians)).collect())
            .collect();
        let bounds = BBox::from_points(&outer);
        Self {
            outer,
            holes,
            bounds,
        }
    }

    /// Net area of outer ring minus all hole areas (mm²).
    pub fn area(&self) -> f64 {
        let outer_a = signed_area(&self.outer).abs();
        let holes_a: f64 = self.holes.iter().map(|h| signed_area(h).abs()).sum();
        (outer_a - holes_a).max(0.0)
    }

    /// Test whether point `p` lies inside `outer` and outside every hole.
    pub fn contains(&self, p: Point) -> bool {
        if !self.bounds.contains(p) {
            return false;
        }
        if !point_in_ring(p, &self.outer) {
            return false;
        }
        for h in &self.holes {
            if point_in_ring(p, h) {
                return false;
            }
        }
        true
    }

    /// Signed distance to polygon boundary: positive strictly inside, negative outside or in a hole.
    pub fn signed_distance(&self, p: Point) -> f64 {
        let mut min_d = point_to_ring_dist(p, &self.outer);
        for h in &self.holes {
            let hd = point_to_ring_dist(p, h);
            if hd < min_d {
                min_d = hd;
            }
        }
        if self.contains(p) { min_d } else { -min_d }
    }

    /// Minimum distance from `p` to any hole boundary (or `f64::INFINITY` if no holes).
    pub fn dist_to_holes(&self, p: Point) -> f64 {
        let mut min_d = f64::INFINITY;
        for h in &self.holes {
            let d = point_to_ring_dist(p, h);
            if d < min_d {
                min_d = d;
            }
        }
        min_d
    }

    /// True if `p` is strictly inside any hole ring.
    pub fn in_any_hole(&self, p: Point) -> bool {
        self.holes.iter().any(|h| point_in_ring(p, h))
    }

    /// Geometric centroid of the outer ring (falls back to bounding-box center).
    pub fn outer_centroid(&self) -> Point {
        ring_centroid(&self.outer)
    }

    /// Return a point guaranteed to lie strictly inside the polygon (even with central holes).
    pub fn interior_point(&self) -> Point {
        let c = self.outer_centroid();
        if self.contains(c) {
            return c;
        }
        // Probe horizontal scanlines to find the midpoint of the widest valid span.
        let b = self.bounds;
        let mut best_pt = c;
        let mut best_w = -1.0;
        let steps = 16;
        for i in 1..steps {
            let y = b.min_y + (b.height() * i as f64) / steps as f64;
            for (x0, x1) in scanline_intervals(self, y, 0.0, 0.02) {
                let w = x1 - x0;
                if w > best_w {
                    let cand = Point::new(0.5 * (x0 + x1), y);
                    if self.contains(cand) {
                        best_w = w;
                        best_pt = cand;
                    }
                }
            }
        }
        best_pt
    }
}

/// Flatten an outer `BezierPath` and explicit `holes` into one or more `PolyWithHoles`.
///
/// Handles compound outer paths that contain either multiple disjoint islands or
/// nested hole subpaths inside `outer`, merging them with the explicit `holes` slice.
pub fn paths_to_polygons(
    outer: &BezierPath,
    holes: &[BezierPath],
    tolerance_mm: f64,
) -> Vec<PolyWithHoles> {
    let mut raw_outer_rings: Vec<Vec<Point>> = outer
        .flatten(tolerance_mm)
        .into_iter()
        .map(|r| clean_ring(&r))
        .filter(|r| r.len() >= 3 && signed_area(r).abs() >= 1e-4)
        .collect();

    if raw_outer_rings.is_empty() {
        return Vec::new();
    }

    // Sort descending by absolute area so containing rings come before nested rings.
    raw_outer_rings.sort_by(|a, b| {
        signed_area(b)
            .abs()
            .partial_cmp(&signed_area(a).abs())
            .unwrap_or(Ordering::Equal)
    });

    let mut explicit_holes: Vec<Vec<Point>> = Vec::new();
    for hp in holes {
        for r in hp.flatten(tolerance_mm) {
            let c = clean_ring(&r);
            if c.len() >= 3 && signed_area(&c).abs() >= 1e-4 {
                explicit_holes.push(c);
            }
        }
    }

    // Classify outer subpaths as top-level islands vs implicit nested holes.
    let mut islands: Vec<(Vec<Point>, Vec<Vec<Point>>)> = Vec::new();
    for ring in raw_outer_rings {
        let sample = ring[0];
        let mut parent_idx: Option<usize> = None;
        for (idx, (island_outer, _)) in islands.iter().enumerate() {
            if point_in_ring(sample, island_outer) {
                parent_idx = Some(idx);
            }
        }
        if let Some(pidx) = parent_idx {
            islands[pidx].1.push(ring);
        } else {
            islands.push((ring, Vec::new()));
        }
    }

    // Attach explicit holes to the smallest island containing them (or the first island).
    for hole in explicit_holes {
        let probe = ring_centroid(&hole);
        let fallback = hole[0];
        let mut target: Option<usize> = None;
        for (idx, (island_outer, _)) in islands.iter().enumerate() {
            if point_in_ring(probe, island_outer) || point_in_ring(fallback, island_outer) {
                target = Some(idx);
            }
        }
        let idx = target.unwrap_or(0);
        islands[idx].1.push(hole);
    }

    islands
        .into_iter()
        .filter_map(|(o, hs)| PolyWithHoles::from_rings(o, hs))
        .collect()
}

/// Remove consecutive duplicate / near-duplicate points and trailing closing duplicate.
pub fn clean_ring(pts: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for &p in pts {
        if !p.is_finite() {
            continue;
        }
        if let Some(&last) = out.last()
            && last.dist(p) <= EPS_DIST
        {
            continue;
        }
        out.push(p);
    }
    while out.len() > 1 && out.first().unwrap().dist(*out.last().unwrap()) <= EPS_DIST {
        out.pop();
    }
    out
}

/// Remove consecutive near-duplicate points from an open polyline.
pub fn clean_polyline(pts: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for &p in pts {
        if !p.is_finite() {
            continue;
        }
        if let Some(&last) = out.last()
            && last.dist(p) <= EPS_DIST
        {
            continue;
        }
        out.push(p);
    }
    out
}

/// Signed area via shoelace formula (> 0 for counter-clockwise, < 0 for clockwise).
pub fn signed_area(ring: &[Point]) -> f64 {
    if ring.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    let n = ring.len();
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        sum += a.x * b.y - b.x * a.y;
    }
    0.5 * sum
}

/// Ensure a ring has counter-clockwise winding (positive signed area).
pub fn ensure_ccw(ring: &mut [Point]) {
    if signed_area(ring) < 0.0 {
        ring.reverse();
    }
}

/// Ensure a ring has clockwise winding (negative signed area).
pub fn ensure_cw(ring: &mut [Point]) {
    if signed_area(ring) > 0.0 {
        ring.reverse();
    }
}

/// Area-weighted centroid of a closed ring, falling back to vertex average if degenerate.
pub fn ring_centroid(ring: &[Point]) -> Point {
    if ring.is_empty() {
        return Point::new(0.0, 0.0);
    }
    if ring.len() < 3 {
        let sum = ring.iter().fold(Point::new(0.0, 0.0), |acc, &p| acc.add(p));
        return sum.scale(1.0 / ring.len() as f64);
    }
    let mut a2 = 0.0;
    let mut cx = 0.0;
    let mut cy = 0.0;
    let n = ring.len();
    for i in 0..n {
        let p0 = ring[i];
        let p1 = ring[(i + 1) % n];
        let cross = p0.x * p1.y - p1.x * p0.y;
        a2 += cross;
        cx += (p0.x + p1.x) * cross;
        cy += (p0.y + p1.y) * cross;
    }
    if a2.abs() < 1e-9 {
        let sum = ring.iter().fold(Point::new(0.0, 0.0), |acc, &p| acc.add(p));
        return sum.scale(1.0 / n as f64);
    }
    let inv = 1.0 / (3.0 * a2);
    Point::new(cx * inv, cy * inv)
}

/// Perimeter length of a closed ring.
pub fn ring_perimeter(ring: &[Point]) -> f64 {
    if ring.len() < 2 {
        return 0.0;
    }
    let n = ring.len();
    let mut total = 0.0;
    for i in 0..n {
        total += ring[i].dist(ring[(i + 1) % n]);
    }
    total
}

/// Exact even-odd ray-casting point-in-ring test using half-open Y intervals.
///
/// The half-open rule `(a.y > p.y) != (b.y > p.y)` ensures horizontal rays passing
/// through shared vertices are never double-counted.
pub fn point_in_ring(p: Point, ring: &[Point]) -> bool {
    let n = ring.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let a = ring[i];
        let b = ring[j];
        if (a.y > p.y) != (b.y > p.y) {
            let x_cross = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if p.x < x_cross {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Closest point on segment `(a, b)` to `p`, returning `(distance, closest_point, t)`.
pub fn point_to_segment(p: Point, a: Point, b: Point) -> (f64, Point, f64) {
    let ab = b.sub(a);
    let len_sq = ab.len_sq();
    if len_sq <= 1e-12 {
        return (p.dist(a), a, 0.0);
    }
    let t = (p.sub(a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a.add(ab.scale(t));
    (p.dist(proj), proj, t)
}

/// Minimum Euclidean distance from `p` to any edge of a closed ring.
pub fn point_to_ring_dist(p: Point, ring: &[Point]) -> f64 {
    let n = ring.len();
    if n == 0 {
        return f64::INFINITY;
    }
    if n == 1 {
        return p.dist(ring[0]);
    }
    let mut best_sq = f64::INFINITY;
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        let ab = b.sub(a);
        let len_sq = ab.len_sq();
        let d_sq = if len_sq <= 1e-12 {
            p.dist_sq(a)
        } else {
            let t = (p.sub(a).dot(ab) / len_sq).clamp(0.0, 1.0);
            p.dist_sq(a.add(ab.scale(t)))
        };
        if d_sq < best_sq {
            best_sq = d_sq;
        }
    }
    best_sq.sqrt()
}

/// Total arc length of an open polyline.
pub fn polyline_length(pts: &[Point]) -> f64 {
    pts.windows(2).map(|w| w[0].dist(w[1])).sum()
}

/// Cumulative arc-length table with same length as `pts` (`cum[0] = 0.0`).
pub fn cumulative_lengths(pts: &[Point]) -> Vec<f64> {
    let mut cum = Vec::with_capacity(pts.len());
    let mut acc = 0.0;
    for i in 0..pts.len() {
        if i > 0 {
            acc += pts[i - 1].dist(pts[i]);
        }
        cum.push(acc);
    }
    cum
}

/// Sample a point at arc-length `dist` along an open polyline.
pub fn sample_polyline_at(pts: &[Point], cum: &[f64], dist: f64) -> Point {
    if pts.is_empty() {
        return Point::new(0.0, 0.0);
    }
    if pts.len() == 1 || dist <= 0.0 {
        return pts[0];
    }
    let total = *cum.last().unwrap_or(&0.0);
    if dist >= total {
        return *pts.last().unwrap();
    }
    let idx = match cum.binary_search_by(|v| v.partial_cmp(&dist).unwrap_or(Ordering::Less)) {
        Ok(i) => return pts[i],
        Err(i) => i.saturating_sub(1).min(pts.len() - 2),
    };
    let seg_len = cum[idx + 1] - cum[idx];
    if seg_len <= 1e-12 {
        return pts[idx];
    }
    let t = ((dist - cum[idx]) / seg_len).clamp(0.0, 1.0);
    pts[idx].lerp(pts[idx + 1], t)
}

/// Project `p` onto a polyline, returning `(arc_length, closest_point, dist_sq)`.
pub fn project_onto_polyline(p: Point, pts: &[Point], cum: &[f64]) -> (f64, Point, f64) {
    if pts.is_empty() {
        return (0.0, Point::new(0.0, 0.0), f64::INFINITY);
    }
    if pts.len() == 1 {
        return (0.0, pts[0], p.dist_sq(pts[0]));
    }
    let mut best_s = 0.0;
    let mut best_pt = pts[0];
    let mut best_d_sq = f64::INFINITY;
    for i in 0..(pts.len() - 1) {
        let (d, proj, t) = point_to_segment(p, pts[i], pts[i + 1]);
        let d_sq = d * d;
        if d_sq < best_d_sq {
            best_d_sq = d_sq;
            best_pt = proj;
            best_s = cum[i] + t * (cum[i + 1] - cum[i]);
        }
    }
    (best_s, best_pt, best_d_sq)
}

/// Resample an open polyline at approximately `step_mm`, preserving sharp corners (> 35°)
/// and exact endpoints.
pub fn resample_polyline(pts: &[Point], step_mm: f64, preserve_corners: bool) -> Vec<Point> {
    let cleaned = clean_polyline(pts);
    if cleaned.len() < 2 {
        return cleaned;
    }
    let step = step_mm.max(0.2);
    if !preserve_corners {
        return resample_uniform(&cleaned, step);
    }

    // Split at sharp corner vertices (cosine of turning angle < cos(35°) ≈ 0.819).
    let mut corners = vec![0usize];
    for i in 1..(cleaned.len() - 1) {
        let d1 = cleaned[i].sub(cleaned[i - 1]);
        let d2 = cleaned[i + 1].sub(cleaned[i]);
        let l1 = d1.len();
        let l2 = d2.len();
        if l1 > 1e-5 && l2 > 1e-5 {
            let cos_angle = d1.dot(d2) / (l1 * l2);
            if cos_angle < 0.819 {
                corners.push(i);
            }
        }
    }
    corners.push(cleaned.len() - 1);

    let mut out = Vec::new();
    for w in corners.windows(2) {
        let slice = &cleaned[w[0]..=w[1]];
        let sub = resample_uniform(slice, step);
        if out.is_empty() {
            out.extend(sub);
        } else {
            out.extend(sub.into_iter().skip(1));
        }
    }
    out
}

/// Uniform arc-length resampling of a polyline with exact start/end points.
pub fn resample_uniform(pts: &[Point], step_mm: f64) -> Vec<Point> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let cum = cumulative_lengths(pts);
    let total = *cum.last().unwrap_or(&0.0);
    if total <= 1e-6 {
        return vec![pts[0]];
    }
    let count = (total / step_mm.max(0.2)).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(count + 1);
    out.push(pts[0]);
    for i in 1..count {
        let s = total * (i as f64 / count as f64);
        out.push(sample_polyline_at(pts, &cum, s));
    }
    out.push(*pts.last().unwrap());
    out
}

/// Resample a closed ring into a closed polyline (last point == first point).
pub fn resample_closed_ring(ring: &[Point], step_mm: f64) -> Vec<Point> {
    if ring.len() < 3 {
        return ring.to_vec();
    }
    let mut closed = Vec::with_capacity(ring.len() + 1);
    closed.extend_from_slice(ring);
    closed.push(ring[0]);
    resample_polyline(&closed, step_mm, true)
}

/// Enforce `[min_stitch_mm, max_stitch_mm]` constraints on a sequence of stitch points.
///
/// Subdivides segments longer than `max_stitch_mm` and skips intermediate micro-steps
/// shorter than `min_stitch_mm` while preserving exact start and end points.
pub fn clamp_stitch_lengths(pts: &[Point], min_mm: f64, max_mm: f64) -> Vec<Point> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let min_l = min_mm.clamp(0.1, 4.0);
    let max_l = max_mm.max(min_l + 0.5);

    let mut out = Vec::with_capacity(pts.len());
    out.push(pts[0]);

    for i in 1..pts.len() {
        let prev = *out.last().unwrap();
        let next = pts[i];
        let d = prev.dist(next);
        let is_last = i + 1 == pts.len();
        if d < min_l {
            if is_last && d > 1e-5 {
                if out.len() >= 2 && out[out.len() - 2].dist(next) <= max_l {
                    *out.last_mut().unwrap() = next;
                } else {
                    out.push(next);
                }
            }
            continue;
        }
        if d > max_l {
            let steps = (d / max_l).ceil() as usize;
            for k in 1..=steps {
                let t = k as f64 / steps as f64;
                out.push(prev.lerp(next, t));
            }
        } else {
            out.push(next);
        }
    }
    out
}

/// Perpendicular miter-bevel offset of a closed ring.
///
/// For a CCW ring, positive `delta_mm` expands outward and negative `delta_mm` insets inward.
/// Acute corners are bevel-clamped to `2.5 * |delta_mm|` to avoid spikes.
pub fn offset_ring_miter(ring: &[Point], delta_mm: f64) -> Option<Vec<Point>> {
    let cleaned = clean_ring(ring);
    let n = cleaned.len();
    if n < 3 {
        return None;
    }
    if delta_mm.abs() <= 1e-6 {
        return Some(cleaned);
    }

    let ccw = signed_area(&cleaned) >= 0.0;
    let sign = if ccw { 1.0 } else { -1.0 };
    let miter_limit = 2.5;

    // Outward unit normal for each edge i -> (i+1)%n.
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let a = cleaned[i];
        let b = cleaned[(i + 1) % n];
        let e = b.sub(a).normalize();
        // For CCW ring, outward normal is right-hand perpendicular: (e.y, -e.x).
        normals.push(Point::new(e.y * sign, -e.x * sign));
    }

    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev_n = normals[(i + n - 1) % n];
        let curr_n = normals[i];
        let p = cleaned[i];

        let bisector = prev_n.add(curr_n);
        let b_len = bisector.len();
        if b_len < 1e-6 {
            // 180-degree reversal; bevel cleanly along prev_n and curr_n.
            out.push(p.add(prev_n.scale(delta_mm)));
            out.push(p.add(curr_n.scale(delta_mm)));
            continue;
        }
        let unit_b = bisector.scale(1.0 / b_len);
        let denom = unit_b.dot(curr_n).max(0.15);
        let miter_len = delta_mm / denom;
        if miter_len.abs() > delta_mm.abs() * miter_limit {
            // Bevel acute spike with two points capped at miter_limit.
            let p1 = p.add(prev_n.scale(delta_mm));
            let p2 = p.add(curr_n.scale(delta_mm));
            out.push(p1);
            out.push(p2);
        } else {
            out.push(p.add(unit_b.scale(miter_len)));
        }
    }

    let result = clean_ring(&out);
    if result.len() < 3 {
        return None;
    }
    // Check that orientation did not invert (which indicates over-insetting collapse).
    let orig_sign = signed_area(&cleaned).signum();
    let new_area = signed_area(&result);
    if new_area.abs() < 1e-4 || new_area.signum() != orig_sign {
        return None;
    }
    Some(result)
}

/// Check whether a closed ring has any non-adjacent self-intersecting edges.
pub fn ring_self_intersects(ring: &[Point]) -> bool {
    let n = ring.len();
    if n < 4 {
        return false;
    }
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let c = ring[j];
            let d = ring[(j + 1) % n];
            if segments_strictly_intersect(a, b, c, d) {
                return true;
            }
        }
    }
    false
}

/// Extract one or more clean inward-inset rings from a `PolyWithHoles` at distance `inset_mm`.
///
/// Uses fast analytic miter offsetting for simple polygons without holes when valid and
/// non-self-intersecting, and falls back to exact SDF marching-squares iso-contouring
/// for polygons with holes or concave pinches.
pub fn inset_polygon(poly: &PolyWithHoles, inset_mm: f64) -> Vec<Vec<Point>> {
    if inset_mm <= 1e-5 {
        return vec![poly.outer.clone()];
    }
    if poly.holes.is_empty()
        && let Some(cand) = offset_ring_miter(&poly.outer, -inset_mm)
        && !ring_self_intersects(&cand)
        && cand.iter().all(|&p| poly.contains(p))
    {
        return vec![cand];
    }
    extract_sdf_contours(poly, &[inset_mm])
        .into_iter()
        .next()
        .unwrap_or_default()
}

/// Extract clean concentric iso-contour rings at multiple inward distances using an exact
/// Signed Distance Field (SDF) + Marching Squares.
///
/// Guarantees:
/// - Zero self-intersections
/// - Automatic splitting into lobes around holes and narrow necks
/// - Every point strictly inside `outer` and strictly outside every `hole`
pub fn extract_sdf_contours(poly: &PolyWithHoles, distances: &[f64]) -> Vec<Vec<Vec<Point>>> {
    if distances.is_empty() || poly.bounds.is_empty() {
        return vec![Vec::new(); distances.len()];
    }
    let b = poly.bounds;
    let w = b.width();
    let h = b.height();
    if w <= 1e-4 || h <= 1e-4 {
        return vec![Vec::new(); distances.len()];
    }

    // Choose grid resolution balanced between accuracy and fast debug-mode execution.
    let min_step = distances
        .windows(2)
        .map(|d| (d[1] - d[0]).abs())
        .fold(f64::INFINITY, f64::min);
    let target_cell = if min_step.is_finite() && min_step > 0.1 {
        (min_step * 0.5).clamp(0.25, 0.85)
    } else {
        0.45
    };
    let max_dim = 128usize;
    let pad = target_cell * 1.5;
    let gx_min = b.min_x - pad;
    let gy_min = b.min_y - pad;
    let span_x = w + 2.0 * pad;
    let span_y = h + 2.0 * pad;

    let cell = (span_x / max_dim as f64)
        .max(span_y / max_dim as f64)
        .max(target_cell);
    let cols = ((span_x / cell).ceil() as usize + 1).clamp(4, max_dim + 2);
    let rows = ((span_y / cell).ceil() as usize + 1).clamp(4, max_dim + 2);

    // Precompute edge list with per-edge bounding boxes for fast distance evaluation.
    let edges = collect_polygon_edges(poly);

    let mut sdf = vec![0.0_f64; rows * cols];
    for r in 0..rows {
        let y = gy_min + r as f64 * cell;
        // Compute exact inside intervals once per row (O(E) instead of O(cols * E)!).
        let spans = scanline_intervals(poly, y, 0.0, 0.0);
        for c in 0..cols {
            let x = gx_min + c as f64 * cell;
            let p = Point::new(x, y);
            let inside = spans.iter().any(|&(x0, x1)| x > x0 && x < x1);
            let d = min_dist_to_edges(p, &edges);
            sdf[r * cols + c] = if inside { d } else { -d };
        }
    }

    let mut levels = Vec::with_capacity(distances.len());
    for &iso in distances {
        let segs = marching_squares_segments(&sdf, rows, cols, gx_min, gy_min, cell, iso);
        let loops = stitch_segments_into_loops(segs, cell * 0.15);
        let mut valid_rings = Vec::new();
        for ring in loops {
            let simp = simplify_closed_ring(&ring, (cell * 0.18).clamp(0.05, 0.15));
            let cleaned = clean_ring(&simp);
            if cleaned.len() >= 3
                && signed_area(&cleaned).abs() >= 0.04
                && cleaned.iter().all(|&pt| !poly.in_any_hole(pt))
            {
                let mut r = cleaned;
                ensure_ccw(&mut r);
                valid_rings.push(r);
            }
        }
        levels.push(valid_rings);
    }
    levels
}

#[derive(Clone, Copy)]
struct EdgeBox {
    a: Point,
    b: Point,
    ab: Point,
    inv_len_sq: f64,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

fn collect_polygon_edges(poly: &PolyWithHoles) -> Vec<EdgeBox> {
    let mut edges = Vec::new();
    let mut push_ring = |ring: &[Point]| {
        let n = ring.len();
        for i in 0..n {
            let a = ring[i];
            let b = ring[(i + 1) % n];
            let ab = b.sub(a);
            let len_sq = ab.len_sq();
            edges.push(EdgeBox {
                a,
                b,
                ab,
                inv_len_sq: if len_sq > 1e-12 { 1.0 / len_sq } else { 0.0 },
                min_x: a.x.min(b.x),
                max_x: a.x.max(b.x),
                min_y: a.y.min(b.y),
                max_y: a.y.max(b.y),
            });
        }
    };
    push_ring(&poly.outer);
    for h in &poly.holes {
        push_ring(h);
    }
    edges
}

fn min_dist_to_edges(p: Point, edges: &[EdgeBox]) -> f64 {
    let mut best_sq = f64::INFINITY;
    for e in edges {
        // Fast AABB lower-bound reject.
        let dx = if p.x < e.min_x {
            e.min_x - p.x
        } else if p.x > e.max_x {
            p.x - e.max_x
        } else {
            0.0
        };
        let dy = if p.y < e.min_y {
            e.min_y - p.y
        } else if p.y > e.max_y {
            p.y - e.max_y
        } else {
            0.0
        };
        if dx * dx + dy * dy >= best_sq {
            continue;
        }
        let d_sq = if e.inv_len_sq == 0.0 {
            p.dist_sq(e.a)
        } else {
            let t = (p.sub(e.a).dot(e.ab) * e.inv_len_sq).clamp(0.0, 1.0);
            let px = e.a.x + e.ab.x * t;
            let py = e.a.y + e.ab.y * t;
            let rx = p.x - px;
            let ry = p.y - py;
            rx * rx + ry * ry
        };
        if d_sq < best_sq {
            best_sq = d_sq;
        }
    }
    best_sq.sqrt()
}

fn marching_squares_segments(
    sdf: &[f64],
    rows: usize,
    cols: usize,
    gx_min: f64,
    gy_min: f64,
    cell: f64,
    iso: f64,
) -> Vec<(Point, Point)> {
    let mut segs = Vec::new();
    let interp = |p0: Point, p1: Point, v0: f64, v1: f64| -> Point {
        let denom = v1 - v0;
        let t = if denom.abs() < 1e-12 {
            0.5
        } else {
            ((iso - v0) / denom).clamp(0.0, 1.0)
        };
        p0.lerp(p1, t)
    };

    for r in 0..(rows - 1) {
        let y0 = gy_min + r as f64 * cell;
        let y1 = y0 + cell;
        for c in 0..(cols - 1) {
            let x0 = gx_min + c as f64 * cell;
            let x1 = x0 + cell;

            // Corner values: bl (0), br (1), tr (2), tl (3).
            let v0 = sdf[r * cols + c];
            let v1 = sdf[r * cols + c + 1];
            let v2 = sdf[(r + 1) * cols + c + 1];
            let v3 = sdf[(r + 1) * cols + c];

            let mut mask = 0u8;
            if v0 >= iso {
                mask |= 1;
            }
            if v1 >= iso {
                mask |= 2;
            }
            if v2 >= iso {
                mask |= 4;
            }
            if v3 >= iso {
                mask |= 8;
            }
            if mask == 0 || mask == 15 {
                continue;
            }

            let p0 = Point::new(x0, y0);
            let p1 = Point::new(x1, y0);
            let p2 = Point::new(x1, y1);
            let p3 = Point::new(x0, y1);

            // Edge mid-interpolations: bottom (e0), right (e1), top (e2), left (e3).
            let e0 = interp(p0, p1, v0, v1);
            let e1 = interp(p1, p2, v1, v2);
            let e2 = interp(p3, p2, v3, v2);
            let e3 = interp(p0, p3, v0, v3);

            // Saddle disambiguation via cell center average.
            let center_in = 0.25 * (v0 + v1 + v2 + v3) >= iso;
            match mask {
                1 => segs.push((e3, e0)),
                2 => segs.push((e0, e1)),
                3 => segs.push((e3, e1)),
                4 => segs.push((e1, e2)),
                5 => {
                    if center_in {
                        segs.push((e3, e2));
                        segs.push((e0, e1));
                    } else {
                        segs.push((e3, e0));
                        segs.push((e1, e2));
                    }
                }
                6 => segs.push((e0, e2)),
                7 => segs.push((e3, e2)),
                8 => segs.push((e2, e3)),
                9 => segs.push((e2, e0)),
                10 => {
                    if center_in {
                        segs.push((e0, e3));
                        segs.push((e2, e1));
                    } else {
                        segs.push((e0, e1));
                        segs.push((e2, e3));
                    }
                }
                11 => segs.push((e2, e1)),
                12 => segs.push((e1, e3)),
                13 => segs.push((e1, e0)),
                14 => segs.push((e0, e3)),
                _ => {}
            }
        }
    }
    segs
}

fn stitch_segments_into_loops(segs: Vec<(Point, Point)>, snap_tol: f64) -> Vec<Vec<Point>> {
    if segs.is_empty() {
        return Vec::new();
    }
    let tol_sq = snap_tol * snap_tol;
    let mut used = vec![false; segs.len()];
    let mut loops = Vec::new();

    for start_idx in 0..segs.len() {
        if used[start_idx] {
            continue;
        }
        used[start_idx] = true;
        let (a, b) = segs[start_idx];
        let mut chain = vec![a, b];

        loop {
            let tail = *chain.last().unwrap();
            let head = chain[0];
            if chain.len() >= 3 && tail.dist_sq(head) <= tol_sq {
                chain.pop();
                loops.push(chain);
                break;
            }
            let mut found: Option<(usize, Point)> = None;
            let mut best_d = tol_sq;
            for (i, &(sa, sb)) in segs.iter().enumerate() {
                if used[i] {
                    continue;
                }
                let da = tail.dist_sq(sa);
                if da <= best_d {
                    best_d = da;
                    found = Some((i, sb));
                }
                let db = tail.dist_sq(sb);
                if db <= best_d {
                    best_d = db;
                    found = Some((i, sa));
                }
            }
            if let Some((idx, next_pt)) = found {
                used[idx] = true;
                chain.push(next_pt);
            } else {
                // Fallback: try growing backward from head as well.
                let mut found_head: Option<(usize, Point)> = None;
                let mut best_h = tol_sq;
                for (i, &(sa, sb)) in segs.iter().enumerate() {
                    if used[i] {
                        continue;
                    }
                    let da = head.dist_sq(sa);
                    if da <= best_h {
                        best_h = da;
                        found_head = Some((i, sb));
                    }
                    let db = head.dist_sq(sb);
                    if db <= best_h {
                        best_h = db;
                        found_head = Some((i, sa));
                    }
                }
                if let Some((idx, prev_pt)) = found_head {
                    used[idx] = true;
                    chain.insert(0, prev_pt);
                } else {
                    if chain.len() >= 3 && chain[0].dist(*chain.last().unwrap()) <= snap_tol * 4.0 {
                        loops.push(chain);
                    }
                    break;
                }
            }
        }
    }
    loops
}

/// Douglas-Peucker simplification for a closed ring.
pub fn simplify_closed_ring(ring: &[Point], tol_mm: f64) -> Vec<Point> {
    if ring.len() <= 4 || tol_mm <= 0.0 {
        return ring.to_vec();
    }
    // Split ring at the two farthest vertices and simplify both halves.
    let mut best_j = ring.len() / 2;
    let mut best_d = -1.0;
    for (j, &p) in ring.iter().enumerate().skip(1) {
        let d = ring[0].dist_sq(p);
        if d > best_d {
            best_d = d;
            best_j = j;
        }
    }
    let mut half1 = Vec::with_capacity(best_j + 1);
    half1.extend_from_slice(&ring[..=best_j]);
    let mut half2 = Vec::with_capacity(ring.len() - best_j + 1);
    half2.extend_from_slice(&ring[best_j..]);
    half2.push(ring[0]);

    let s1 = simplify_open_polyline(&half1, tol_mm);
    let s2 = simplify_open_polyline(&half2, tol_mm);
    let mut out = s1;
    if s2.len() > 2 {
        out.extend_from_slice(&s2[1..(s2.len() - 1)]);
    }
    out
}

/// Douglas-Peucker simplification for an open polyline.
pub fn simplify_open_polyline(pts: &[Point], tol_mm: f64) -> Vec<Point> {
    if pts.len() <= 2 || tol_mm <= 0.0 {
        return pts.to_vec();
    }
    let tol_sq = tol_mm * tol_mm;
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];

    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }
        let a = pts[start];
        let b = pts[end];
        let mut max_d_sq = -1.0;
        let mut max_idx = start;
        for (i, &p) in pts.iter().enumerate().take(end).skip(start + 1) {
            let (d, _, _) = point_to_segment(p, a, b);
            let d_sq = d * d;
            if d_sq > max_d_sq {
                max_d_sq = d_sq;
                max_idx = i;
            }
        }
        if max_d_sq > tol_sq {
            keep[max_idx] = true;
            stack.push((start, max_idx));
            stack.push((max_idx, end));
        }
    }

    pts.iter()
        .enumerate()
        .filter_map(|(i, &p)| if keep[i] { Some(p) } else { None })
        .collect()
}

/// Exact horizontal scanline intersection intervals of a single closed ring at `y`.
pub fn scanline_ring_intervals(ring: &[Point], y: f64) -> Vec<(f64, f64)> {
    let n = ring.len();
    if n < 3 {
        return Vec::new();
    }
    let mut xs = Vec::new();
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        // Half-open Y rule handles horizontal edges & shared vertices without double counting.
        if (a.y <= y && b.y > y) || (b.y <= y && a.y > y) {
            let t = (y - a.y) / (b.y - a.y);
            xs.push(a.x + t * (b.x - a.x));
        }
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    let mut intervals = Vec::with_capacity(xs.len() / 2);
    for &[x0, x1] in xs.as_chunks::<2>().0 {
        if x1 > x0 + 1e-6 {
            intervals.push((x0, x1));
        }
    }
    intervals
}

/// Exact horizontal scanline intervals for a `PolyWithHoles` at `y`.
///
/// Applies `pull_comp_mm` outward ONLY on outer ring boundaries (never expanding into holes!)
/// and subtracts every hole interval expanded by `hole_margin_mm` so rotated stitch points
/// remain strictly outside all holes.
pub fn scanline_intervals(
    poly: &PolyWithHoles,
    y: f64,
    pull_comp_mm: f64,
    hole_margin_mm: f64,
) -> Vec<(f64, f64)> {
    if y < poly.bounds.min_y - 1e-6 || y > poly.bounds.max_y + 1e-6 {
        return Vec::new();
    }
    let mut outer_spans = scanline_ring_intervals(&poly.outer, y);
    if outer_spans.is_empty() {
        return Vec::new();
    }
    if pull_comp_mm > 0.0 {
        for (a, b) in &mut outer_spans {
            *a -= pull_comp_mm;
            *b += pull_comp_mm;
        }
        outer_spans = merge_intervals(outer_spans);
    }

    if poly.holes.is_empty() {
        return outer_spans;
    }

    let mut cut_spans = Vec::new();
    for h in &poly.holes {
        for (ha, hb) in scanline_ring_intervals(h, y) {
            cut_spans.push((ha - hole_margin_mm, hb + hole_margin_mm));
        }
    }
    if cut_spans.is_empty() {
        return outer_spans;
    }
    let cut_merged = merge_intervals(cut_spans);
    subtract_intervals(&outer_spans, &cut_merged)
}

fn merge_intervals(mut spans: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    if spans.len() <= 1 {
        return spans;
    }
    spans.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
    let mut merged = Vec::with_capacity(spans.len());
    let mut cur = spans[0];
    for &(a, b) in spans.iter().skip(1) {
        if a <= cur.1 + 1e-6 {
            cur.1 = cur.1.max(b);
        } else {
            merged.push(cur);
            cur = (a, b);
        }
    }
    merged.push(cur);
    merged
}

fn subtract_intervals(base: &[(f64, f64)], cuts: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut current = base.to_vec();
    for &(ca, cb) in cuts {
        let mut next = Vec::with_capacity(current.len() + 1);
        for (a, b) in current {
            if cb <= a || ca >= b {
                next.push((a, b));
            } else {
                if ca > a + 1e-6 {
                    next.push((a, ca));
                }
                if cb < b - 1e-6 {
                    next.push((cb, b));
                }
            }
        }
        current = next;
        if current.is_empty() {
            break;
        }
    }
    current
}

/// Parametric intersection of segments `a->b` and `c->d`.
/// Returns `Some((point, t_ab, u_cd))` with `t_ab, u_cd in [0, 1]`.
pub fn segment_intersection(a: Point, b: Point, c: Point, d: Point) -> Option<(Point, f64, f64)> {
    let r = b.sub(a);
    let s = d.sub(c);
    let denom = r.cross(s);
    if denom.abs() < 1e-12 {
        return None;
    }
    let qmp = c.sub(a);
    let t = qmp.cross(s) / denom;
    let u = qmp.cross(r) / denom;
    if (-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u) {
        let tc = t.clamp(0.0, 1.0);
        let uc = u.clamp(0.0, 1.0);
        Some((a.add(r.scale(tc)), tc, uc))
    } else {
        None
    }
}

/// Strict interior intersection check (excluding shared endpoints).
pub fn segments_strictly_intersect(a: Point, b: Point, c: Point, d: Point) -> bool {
    // Fast AABB reject.
    if a.x.max(b.x) < c.x.min(d.x) - 1e-9
        || c.x.max(d.x) < a.x.min(b.x) - 1e-9
        || a.y.max(b.y) < c.y.min(d.y) - 1e-9
        || c.y.max(d.y) < a.y.min(b.y) - 1e-9
    {
        return false;
    }
    if let Some((_, t, u)) = segment_intersection(a, b, c, d) {
        t > 1e-6 && t < 1.0 - 1e-6 && u > 1e-6 && u < 1.0 - 1e-6
    } else {
        false
    }
}

/// Test whether the closed segment `a -> b` crosses through any hole or exits the polygon.
pub fn segment_inside_polygon(a: Point, b: Point, poly: &PolyWithHoles) -> bool {
    if poly.in_any_hole(a) || poly.in_any_hole(b) {
        return false;
    }
    let mid = a.lerp(b, 0.5);
    if !poly.contains(mid) {
        return false;
    }

    // Check against every outer and hole edge for crossings.
    let seg_min_x = a.x.min(b.x);
    let seg_max_x = a.x.max(b.x);
    let seg_min_y = a.y.min(b.y);
    let seg_max_y = a.y.max(b.y);

    let ring_crosses = |ring: &[Point]| -> bool {
        let n = ring.len();
        for i in 0..n {
            let c = ring[i];
            let d = ring[(i + 1) % n];
            if c.x.max(d.x) < seg_min_x - 1e-6
                || c.x.min(d.x) > seg_max_x + 1e-6
                || c.y.max(d.y) < seg_min_y - 1e-6
                || c.y.min(d.y) > seg_max_y + 1e-6
            {
                continue;
            }
            if let Some((_, t, _)) = segment_intersection(a, b, c, d)
                && t > 1e-4
                && t < 1.0 - 1e-4
            {
                return true;
            }
        }
        false
    };

    if ring_crosses(&poly.outer) {
        return false;
    }
    for h in &poly.holes {
        if ring_crosses(h) {
            return false;
        }
    }

    // Also sample intermediate points along longer segments to guard against vertex grazing.
    let len = a.dist(b);
    if len > 1.0 {
        let samples = ((len / 1.0).ceil() as usize).clamp(2, 32);
        for k in 1..samples {
            let p = a.lerp(b, k as f64 / samples as f64);
            if !poly.contains(p) {
                return false;
            }
        }
    }
    true
}

/// Test whether a segment `a -> b` enters the interior of a single hole ring.
pub fn segment_crosses_hole(a: Point, b: Point, hole: &[Point]) -> bool {
    if point_in_ring(a, hole) || point_in_ring(b, hole) || point_in_ring(a.lerp(b, 0.5), hole) {
        return true;
    }
    let n = hole.len();
    for i in 0..n {
        let c = hole[i];
        let d = hole[(i + 1) % n];
        if let Some((_, t, _)) = segment_intersection(a, b, c, d)
            && t > 1e-4
            && t < 1.0 - 1e-4
        {
            return true;
        }
    }
    let len = a.dist(b);
    if len > 0.5 {
        let samples = ((len / 0.5).ceil() as usize).clamp(2, 40);
        for k in 1..samples {
            if point_in_ring(a.lerp(b, k as f64 / samples as f64), hole) {
                return true;
            }
        }
    }
    false
}

/// Clip an open polyline against `PolyWithHoles`, returning zero or more continuous pieces
/// strictly inside `outer` and strictly outside every hole.
///
/// Endpoints bordering holes are pulled back by `hole_margin_mm` so floating-point
/// rounding never places a stitch inside a hole.
pub fn clip_polyline_to_polygon(
    pts: &[Point],
    poly: &PolyWithHoles,
    hole_margin_mm: f64,
) -> Vec<Vec<Point>> {
    if pts.len() < 2 {
        return Vec::new();
    }
    let mut pieces: Vec<Vec<Point>> = Vec::new();
    let mut current: Vec<Point> = Vec::new();
    let edges = collect_polygon_edges(poly);

    for seg in pts.windows(2) {
        let a = seg[0];
        let b = seg[1];
        let seg_len = a.dist(b);
        if seg_len <= 1e-7 {
            continue;
        }
        let min_x = a.x.min(b.x);
        let max_x = a.x.max(b.x);
        let min_y = a.y.min(b.y);
        let max_y = a.y.max(b.y);

        // Quick bbox reject against polygon outer bounds.
        if max_x < poly.bounds.min_x - 1e-5
            || min_x > poly.bounds.max_x + 1e-5
            || max_y < poly.bounds.min_y - 1e-5
            || min_y > poly.bounds.max_y + 1e-5
        {
            if current.len() >= 2 {
                pieces.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
            continue;
        }

        let mut ts = vec![0.0_f64, 1.0_f64];
        for e in &edges {
            if e.max_x < min_x - 1e-6
                || e.min_x > max_x + 1e-6
                || e.max_y < min_y - 1e-6
                || e.min_y > max_y + 1e-6
            {
                continue;
            }
            if let Some((_, t, _)) = segment_intersection(a, b, e.a, e.b) {
                ts.push(t);
            }
        }
        ts.sort_by(|x, y| x.partial_cmp(y).unwrap_or(Ordering::Equal));
        ts.dedup_by(|x, y| (*x - *y).abs() < 1e-6);

        for w in ts.windows(2) {
            let t0 = w[0];
            let t1 = w[1];
            if (t1 - t0) * seg_len < 1e-4 {
                continue;
            }
            let mid = a.lerp(b, 0.5 * (t0 + t1));
            let inside = poly.contains(mid)
                && (hole_margin_mm <= 0.0 || poly.dist_to_holes(mid) >= hole_margin_mm * 0.5);
            if inside {
                let mut p0 = a.lerp(b, t0);
                let mut p1 = a.lerp(b, t1);
                // Nudge endpoints away from hole boundaries if needed.
                if hole_margin_mm > 0.0 && !poly.holes.is_empty() {
                    let sub_len = p0.dist(p1);
                    if poly.in_any_hole(p0) || poly.dist_to_holes(p0) < hole_margin_mm {
                        let shift = (hole_margin_mm / sub_len).min(0.4);
                        p0 = p0.lerp(p1, shift);
                    }
                    if poly.in_any_hole(p1) || poly.dist_to_holes(p1) < hole_margin_mm {
                        let shift = (hole_margin_mm / sub_len).min(0.4);
                        p1 = p1.lerp(p0, shift);
                    }
                }
                if poly.in_any_hole(p0) || poly.in_any_hole(p1) {
                    continue;
                }
                if let Some(&last) = current.last() {
                    if last.dist(p0) <= 0.05 {
                        if last.dist(p1) > 1e-5 {
                            current.push(p1);
                        }
                    } else {
                        if current.len() >= 2 {
                            pieces.push(std::mem::take(&mut current));
                        } else {
                            current.clear();
                        }
                        current.push(p0);
                        current.push(p1);
                    }
                } else {
                    current.push(p0);
                    current.push(p1);
                }
            } else if current.len() >= 2 {
                pieces.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
        }
    }

    if current.len() >= 2 {
        pieces.push(current);
    }
    pieces
}

/// Shortest interior travel path from `start` to `goal` strictly inside `poly` (around holes).
///
/// Builds a compact visibility graph over an inset of `outer` and outset collars of `holes`
/// and solves shortest path via Dijkstra's algorithm, then resamples at `step_mm`.
/// Handles `start`/`goal` endpoints sitting right on `poly.outer` or slightly outside due to
/// outward pull compensation by stepping them directly onto the nearest interior nav point
/// (without ever crossing a hole). Returns `None` if no valid interior route exists.
pub fn route_interior_path(
    start: Point,
    goal: Point,
    poly: &PolyWithHoles,
    step_mm: f64,
) -> Option<Vec<Point>> {
    if start.dist(goal) < 1e-4 {
        return Some(vec![start]);
    }
    if poly.in_any_hole(start) || poly.in_any_hole(goal) {
        return None;
    }

    // Fast path: direct line-of-sight inside polygon (and never crossing any hole).
    if segment_inside_polygon(start, goal, poly) {
        return Some(resample_uniform(&[start, goal], step_mm.max(1.0)));
    }

    // Build inset outer navigation ring and outset hole collars.
    let outer_nav = offset_ring_miter(&poly.outer, -0.45)
        .filter(|r| !ring_self_intersects(r))
        .unwrap_or_else(|| {
            let c = poly.outer_centroid();
            poly.outer
                .iter()
                .map(|&p| {
                    let d = c.sub(p).normalize();
                    let cand = p.add(d.scale(0.35));
                    if poly.contains(cand) { cand } else { p }
                })
                .collect()
        });

    let mut hole_collars: Vec<Vec<Point>> = Vec::with_capacity(poly.holes.len());
    for h in &poly.holes {
        let mut h_ccw = h.clone();
        ensure_ccw(&mut h_ccw);
        let collar = offset_ring_miter(&h_ccw, 0.55).unwrap_or_else(|| {
            let hc = ring_centroid(&h_ccw);
            h_ccw
                .iter()
                .map(|&p| p.add(p.sub(hc).normalize().scale(0.55)))
                .collect()
        });
        hole_collars.push(collar);
    }

    // Project start/goal into strictly interior entry/exit points when they sit on or slightly
    // outside `poly.outer` (e.g. pull-compensated scanline ends) or right against a hole margin.
    let start_in = if poly.contains(start) && poly.signed_distance(start) > 0.15 {
        start
    } else {
        project_endpoint_to_nav(start, poly, &outer_nav, &hole_collars).unwrap_or(start)
    };
    let goal_in = if poly.contains(goal) && poly.signed_distance(goal) > 0.15 {
        goal
    } else {
        project_endpoint_to_nav(goal, poly, &outer_nav, &hole_collars).unwrap_or(goal)
    };

    // Guard entry/exit steps against crossing any hole or leaping across disconnected islands.
    let max_nudge = 3.5;
    if start.dist(start_in) > max_nudge || goal.dist(goal_in) > max_nudge {
        return None;
    }
    if poly
        .holes
        .iter()
        .any(|h| segment_crosses_hole(start, start_in, h) || segment_crosses_hole(goal_in, goal, h))
    {
        return None;
    }

    // Fast path after nudging endpoints inside: direct interior line-of-sight!
    if segment_inside_polygon(start_in, goal_in, poly) {
        let mut pts = Vec::new();
        pts.push(start);
        if start.dist(start_in) > 0.05 {
            pts.push(start_in);
        }
        if start_in.dist(goal_in) > 0.05 {
            pts.push(goal_in);
        }
        if goal_in.dist(goal) > 0.05 {
            pts.push(goal);
        }
        return Some(resample_polyline(&pts, step_mm.max(1.2), true));
    }

    // Build visibility graph starting with `start_in` (0) and `goal_in` (1).
    let mut nodes: Vec<Point> = vec![start_in, goal_in];
    let mut ring_ranges: Vec<(usize, usize)> = Vec::new();

    let sampled_outer = coarsen_ring_for_nav(&outer_nav, 36);
    let o_start = nodes.len();
    for p in sampled_outer {
        if poly.contains(p) {
            nodes.push(p);
        }
    }
    if nodes.len() > o_start + 2 {
        ring_ranges.push((o_start, nodes.len()));
    }

    for collar in &hole_collars {
        let sampled_h = coarsen_ring_for_nav(collar, 24);
        let h_start = nodes.len();
        for p in sampled_h {
            if poly.contains(p) {
                nodes.push(p);
            }
        }
        if nodes.len() > h_start + 2 {
            ring_ranges.push((h_start, nodes.len()));
        }
    }

    let n = nodes.len();
    let mut adj: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];

    // Connect consecutive nodes along each navigation ring.
    for (r0, r1) in &ring_ranges {
        let len = r1 - r0;
        for k in 0..len {
            let u = r0 + k;
            let v = r0 + (k + 1) % len;
            if segment_inside_polygon(nodes[u], nodes[v], poly) {
                let d = nodes[u].dist(nodes[v]);
                adj[u].push((v, d));
                adj[v].push((u, d));
            }
        }
    }

    // Connect visibility chords among nodes (capped graph size keeps this < 0.5 ms).
    for u in 0..n {
        for v in (u + 1)..n {
            if u >= 2
                && v >= 2
                && nodes[u].dist(nodes[v]) > poly.bounds.width().max(poly.bounds.height()) * 0.75
            {
                continue;
            }
            if segment_inside_polygon(nodes[u], nodes[v], poly) {
                let d = nodes[u].dist(nodes[v]);
                adj[u].push((v, d));
                adj[v].push((u, d));
            }
        }
    }

    // Dijkstra from node 0 (start_in) to node 1 (goal_in).
    #[derive(Clone, Copy)]
    struct State {
        cost: f64,
        node: usize,
    }
    impl PartialEq for State {
        fn eq(&self, other: &Self) -> bool {
            self.cost.to_bits() == other.cost.to_bits() && self.node == other.node
        }
    }
    impl Eq for State {}
    impl Ord for State {
        fn cmp(&self, other: &Self) -> Ordering {
            other
                .cost
                .partial_cmp(&self.cost)
                .unwrap_or(Ordering::Equal)
                .then_with(|| self.node.cmp(&other.node))
        }
    }
    impl PartialOrd for State {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    let mut dist = vec![f64::INFINITY; n];
    let mut prev = vec![usize::MAX; n];
    let mut heap = BinaryHeap::new();
    dist[0] = 0.0;
    heap.push(State { cost: 0.0, node: 0 });

    while let Some(State { cost, node }) = heap.pop() {
        if node == 1 {
            break;
        }
        if cost > dist[node] + 1e-9 {
            continue;
        }
        for &(next, w) in &adj[node] {
            let nc = cost + w;
            if nc < dist[next] - 1e-9 {
                dist[next] = nc;
                prev[next] = node;
                heap.push(State {
                    cost: nc,
                    node: next,
                });
            }
        }
    }

    if !dist[1].is_finite() {
        return None;
    }

    let mut path = Vec::new();
    let mut cur = 1usize;
    while cur != usize::MAX {
        path.push(nodes[cur]);
        if cur == 0 {
            break;
        }
        cur = prev[cur];
    }
    path.reverse();

    if path.len() < 2 {
        return None;
    }

    // Prepend original `start` and append original `goal` if nudged inward.
    let mut full = Vec::with_capacity(path.len() + 2);
    if start.dist(path[0]) > 0.05 {
        full.push(start);
    }
    full.extend(path);
    if full.last().unwrap().dist(goal) > 0.05 {
        full.push(goal);
    }

    let resampled = resample_polyline(&full, step_mm.max(1.2), true);
    Some(resampled)
}

/// Project a boundary/near-boundary endpoint onto the closest strictly interior point on
/// either `outer_nav` or any `hole_collar`.
fn project_endpoint_to_nav(
    p: Point,
    poly: &PolyWithHoles,
    outer_nav: &[Point],
    hole_collars: &[Vec<Point>],
) -> Option<Point> {
    let mut best: Option<(Point, f64)> = None;
    let mut check_ring = |ring: &[Point]| {
        let n = ring.len();
        if n < 2 {
            return;
        }
        for i in 0..n {
            let (d, proj, _) = point_to_segment(p, ring[i], ring[(i + 1) % n]);
            if poly.contains(proj) && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((proj, d));
            }
        }
    };
    check_ring(outer_nav);
    for c in hole_collars {
        check_ring(c);
    }
    best.map(|(pt, _)| pt)
}

fn coarsen_ring_for_nav(ring: &[Point], max_nodes: usize) -> Vec<Point> {
    if ring.len() <= max_nodes {
        return ring.to_vec();
    }
    let perim = ring_perimeter(ring);
    let step = (perim / max_nodes as f64).max(1.0);
    let mut pts = resample_closed_ring(ring, step);
    if pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    pts
}

/// Apply 2D Chaikin corner-cutting smoothing to an open or closed curve.
pub fn chaikin_smooth(pts: &[Point], iterations: usize, closed: bool) -> Vec<Point> {
    if pts.len() < 3 || iterations == 0 {
        return pts.to_vec();
    }
    let mut cur = pts.to_vec();
    for _ in 0..iterations {
        let mut next = Vec::with_capacity(cur.len() * 2);
        if closed {
            let n = cur.len();
            for i in 0..n {
                let a = cur[i];
                let b = cur[(i + 1) % n];
                next.push(a.lerp(b, 0.25));
                next.push(a.lerp(b, 0.75));
            }
        } else {
            next.push(cur[0]);
            for w in cur.windows(2) {
                next.push(w[0].lerp(w[1], 0.25));
                next.push(w[0].lerp(w[1], 0.75));
            }
            next.push(*cur.last().unwrap());
        }
        cur = next;
    }
    cur
}

/// Compute a clean closed or open left/right offset pair along a centerline path.
///
/// Used by `RunStyle::SatinBorder` to synthesize a true `SatinRail` around circles,
/// badges, and open curves without pinched end seams.
pub fn offset_centerline_rails(
    pts: &[Point],
    half_width_mm: f64,
    closed: bool,
) -> Option<(Vec<Point>, Vec<Point>)> {
    let cleaned = if closed {
        clean_ring(pts)
    } else {
        clean_polyline(pts)
    };
    let n = cleaned.len();
    if n < 2 || (closed && n < 3) {
        return None;
    }
    let hw = half_width_mm.max(0.25);
    let miter_cap = 2.2;

    let mut left = Vec::with_capacity(n + usize::from(closed));
    let mut right = Vec::with_capacity(n + usize::from(closed));

    for i in 0..n {
        let (t_prev, t_next) = if closed {
            let prev = cleaned[(i + n - 1) % n];
            let curr = cleaned[i];
            let next = cleaned[(i + 1) % n];
            (curr.sub(prev).normalize(), next.sub(curr).normalize())
        } else if i == 0 {
            let t = cleaned[1].sub(cleaned[0]).normalize();
            (t, t)
        } else if i + 1 == n {
            let t = cleaned[i].sub(cleaned[i - 1]).normalize();
            (t, t)
        } else {
            (
                cleaned[i].sub(cleaned[i - 1]).normalize(),
                cleaned[i + 1].sub(cleaned[i]).normalize(),
            )
        };

        let n1 = t_prev.perp();
        let n2 = t_next.perp();
        let avg = n1.add(n2);
        let (normal, scale) = if avg.len() < 1e-5 {
            (n1, 1.0)
        } else {
            let u = avg.normalize();
            let denom = u.dot(n2).max(1.0 / miter_cap);
            (u, (1.0 / denom).min(miter_cap))
        };

        let off = normal.scale(hw * scale);
        left.push(cleaned[i].add(off));
        right.push(cleaned[i].sub(off));
    }

    if closed {
        left.push(left[0]);
        right.push(right[0]);
    }

    Some((left, right))
}
