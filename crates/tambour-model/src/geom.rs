//! 2D millimeter geometry primitives, Bézier paths, and satin rails.

use serde::{Deserialize, Serialize};

/// A 2D point in millimeters, relative to hoop center `(0.0, 0.0)`.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    #[inline]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }

    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }

    #[inline]
    pub fn scale(self, s: f64) -> Self {
        Self::new(self.x * s, self.y * s)
    }

    #[inline]
    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    #[inline]
    pub fn cross(self, other: Self) -> f64 {
        self.x * other.y - self.y * other.x
    }

    #[inline]
    pub fn len_sq(self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    #[inline]
    pub fn len(self) -> f64 {
        self.len_sq().sqrt()
    }

    #[inline]
    pub fn dist(self, other: Self) -> f64 {
        self.sub(other).len()
    }

    #[inline]
    pub fn dist_sq(self, other: Self) -> f64 {
        self.sub(other).len_sq()
    }

    #[inline]
    pub fn normalize(self) -> Self {
        let l = self.len();
        if l <= 1e-12 {
            Self::new(1.0, 0.0)
        } else {
            Self::new(self.x / l, self.y / l)
        }
    }

    /// 90-degree counter-clockwise perpendicular vector.
    #[inline]
    pub fn perp(self) -> Self {
        Self::new(-self.y, self.x)
    }

    #[inline]
    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
        )
    }

    #[inline]
    pub fn rotate(self, radians: f64) -> Self {
        let (s, c) = radians.sin_cos();
        Self::new(self.x * c - self.y * s, self.x * s + self.y * c)
    }

    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Axis-aligned bounding box in millimeters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BBox {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Default for BBox {
    fn default() -> Self {
        Self::empty()
    }
}

impl BBox {
    pub const fn empty() -> Self {
        Self {
            min_x: f64::INFINITY,
            min_y: f64::INFINITY,
            max_x: f64::NEG_INFINITY,
            max_y: f64::NEG_INFINITY,
        }
    }

    pub const fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub fn from_points(pts: &[Point]) -> Self {
        let mut b = Self::empty();
        for &p in pts {
            b.include(p);
        }
        b
    }

    pub fn is_empty(&self) -> bool {
        !self.min_x.is_finite() || self.min_x > self.max_x || self.min_y > self.max_y
    }

    pub fn include(&mut self, p: Point) {
        if !p.is_finite() {
            return;
        }
        if p.x < self.min_x {
            self.min_x = p.x;
        }
        if p.y < self.min_y {
            self.min_y = p.y;
        }
        if p.x > self.max_x {
            self.max_x = p.x;
        }
        if p.y > self.max_y {
            self.max_y = p.y;
        }
    }

    pub fn union(mut self, other: Self) -> Self {
        if !other.is_empty() {
            self.include(Point::new(other.min_x, other.min_y));
            self.include(Point::new(other.max_x, other.max_y));
        }
        self
    }

    pub fn width(&self) -> f64 {
        if self.is_empty() {
            0.0
        } else {
            (self.max_x - self.min_x).max(0.0)
        }
    }

    pub fn height(&self) -> f64 {
        if self.is_empty() {
            0.0
        } else {
            (self.max_y - self.min_y).max(0.0)
        }
    }

    pub fn center(&self) -> Point {
        if self.is_empty() {
            Point::new(0.0, 0.0)
        } else {
            Point::new(
                0.5 * (self.min_x + self.max_x),
                0.5 * (self.min_y + self.max_y),
            )
        }
    }

    pub fn expand(self, margin: f64) -> Self {
        if self.is_empty() {
            self
        } else {
            Self::new(
                self.min_x - margin,
                self.min_y - margin,
                self.max_x + margin,
                self.max_y + margin,
            )
        }
    }

    pub fn contains(&self, p: Point) -> bool {
        !self.is_empty()
            && p.x >= self.min_x
            && p.x <= self.max_x
            && p.y >= self.min_y
            && p.y <= self.max_y
    }

    /// Replace non-finite empty bounds with zeroed bounds for JSON export safety.
    pub fn normalized(&self) -> Self {
        if self.is_empty() {
            Self::new(0.0, 0.0, 0.0, 0.0)
        } else {
            *self
        }
    }
}

/// Segment inside a 2D vector Bézier path.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PathSegment {
    MoveTo {
        to: Point,
    },
    LineTo {
        to: Point,
    },
    QuadTo {
        ctrl: Point,
        to: Point,
    },
    CubicTo {
        ctrl1: Point,
        ctrl2: Point,
        to: Point,
    },
    Close,
}

/// A 2D vector Bézier path (open or closed).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct BezierPath {
    pub segments: Vec<PathSegment>,
    pub closed: bool,
}

impl BezierPath {
    pub fn new(closed: bool) -> Self {
        Self {
            segments: Vec::new(),
            closed,
        }
    }

    pub fn from_polyline(points: &[Point], closed: bool) -> Self {
        let mut path = Self::new(closed);
        if let Some((&first, rest)) = points.split_first() {
            path.segments.push(PathSegment::MoveTo { to: first });
            for &p in rest {
                path.segments.push(PathSegment::LineTo { to: p });
            }
            if closed && points.len() >= 3 {
                path.segments.push(PathSegment::Close);
            }
        }
        path
    }

    pub fn rect(center: Point, width: f64, height: f64) -> Self {
        let hw = width * 0.5;
        let hh = height * 0.5;
        Self::from_polyline(
            &[
                Point::new(center.x - hw, center.y - hh),
                Point::new(center.x + hw, center.y - hh),
                Point::new(center.x + hw, center.y + hh),
                Point::new(center.x - hw, center.y + hh),
            ],
            true,
        )
    }

    pub fn ellipse(center: Point, rx: f64, ry: f64) -> Self {
        // 4-segment cubic Bézier approximation (kappa = 0.552284749831)
        const K: f64 = 0.552_284_749_831;
        let kx = rx * K;
        let ky = ry * K;
        let p0 = Point::new(center.x + rx, center.y);
        let p1 = Point::new(center.x, center.y + ry);
        let p2 = Point::new(center.x - rx, center.y);
        let p3 = Point::new(center.x, center.y - ry);
        Self {
            segments: vec![
                PathSegment::MoveTo { to: p0 },
                PathSegment::CubicTo {
                    ctrl1: Point::new(center.x + rx, center.y + ky),
                    ctrl2: Point::new(center.x + kx, center.y + ry),
                    to: p1,
                },
                PathSegment::CubicTo {
                    ctrl1: Point::new(center.x - kx, center.y + ry),
                    ctrl2: Point::new(center.x - rx, center.y + ky),
                    to: p2,
                },
                PathSegment::CubicTo {
                    ctrl1: Point::new(center.x - rx, center.y - ky),
                    ctrl2: Point::new(center.x - kx, center.y - ry),
                    to: p3,
                },
                PathSegment::CubicTo {
                    ctrl1: Point::new(center.x + kx, center.y - ry),
                    ctrl2: Point::new(center.x + rx, center.y - ky),
                    to: p0,
                },
                PathSegment::Close,
            ],
            closed: true,
        }
    }

    pub fn circle(center: Point, radius: f64) -> Self {
        Self::ellipse(center, radius, radius)
    }

    /// Flatten all curves into polylines within `tolerance_mm` (clamped >= 0.02 mm).
    pub fn flatten(&self, tolerance_mm: f64) -> Vec<Vec<Point>> {
        let tol = tolerance_mm.clamp(0.02, 5.0);
        let mut polylines: Vec<Vec<Point>> = Vec::new();
        let mut current: Vec<Point> = Vec::new();
        let mut start = Point::new(0.0, 0.0);
        let mut cursor = Point::new(0.0, 0.0);

        for &seg in &self.segments {
            match seg {
                PathSegment::MoveTo { to } => {
                    if current.len() >= 2 {
                        polylines.push(std::mem::take(&mut current));
                    } else {
                        current.clear();
                    }
                    current.push(to);
                    start = to;
                    cursor = to;
                }
                PathSegment::LineTo { to } => {
                    if current.is_empty() {
                        current.push(cursor);
                    }
                    if cursor.dist(to) > 1e-6 {
                        current.push(to);
                    }
                    cursor = to;
                }
                PathSegment::QuadTo { ctrl, to } => {
                    if current.is_empty() {
                        current.push(cursor);
                    }
                    flatten_quad(cursor, ctrl, to, tol, 0, &mut current);
                    cursor = to;
                }
                PathSegment::CubicTo { ctrl1, ctrl2, to } => {
                    if current.is_empty() {
                        current.push(cursor);
                    }
                    flatten_cubic(cursor, ctrl1, ctrl2, to, tol, 0, &mut current);
                    cursor = to;
                }
                PathSegment::Close => {
                    if !current.is_empty() && cursor.dist(start) > 1e-6 {
                        current.push(start);
                    }
                    cursor = start;
                    if current.len() >= 2 {
                        polylines.push(std::mem::take(&mut current));
                    } else {
                        current.clear();
                    }
                }
            }
        }
        if current.len() >= 2 {
            if self.closed
                && current.first().copied() != current.last().copied()
                && let Some(&first) = current.first()
            {
                current.push(first);
            }
            polylines.push(current);
        }
        polylines
    }

    pub fn bounds(&self) -> BBox {
        let mut b = BBox::empty();
        for poly in self.flatten(0.25) {
            for p in poly {
                b.include(p);
            }
        }
        b
    }

    pub fn translate(&mut self, dx: f64, dy: f64) {
        let d = Point::new(dx, dy);
        for seg in &mut self.segments {
            match seg {
                PathSegment::MoveTo { to } | PathSegment::LineTo { to } => *to = to.add(d),
                PathSegment::QuadTo { ctrl, to } => {
                    *ctrl = ctrl.add(d);
                    *to = to.add(d);
                }
                PathSegment::CubicTo { ctrl1, ctrl2, to } => {
                    *ctrl1 = ctrl1.add(d);
                    *ctrl2 = ctrl2.add(d);
                    *to = to.add(d);
                }
                PathSegment::Close => {}
            }
        }
    }

    pub fn scale_about(&mut self, origin: Point, sx: f64, sy: f64) {
        let f = |p: Point| {
            Point::new(
                origin.x + (p.x - origin.x) * sx,
                origin.y + (p.y - origin.y) * sy,
            )
        };
        for seg in &mut self.segments {
            match seg {
                PathSegment::MoveTo { to } | PathSegment::LineTo { to } => *to = f(*to),
                PathSegment::QuadTo { ctrl, to } => {
                    *ctrl = f(*ctrl);
                    *to = f(*to);
                }
                PathSegment::CubicTo { ctrl1, ctrl2, to } => {
                    *ctrl1 = f(*ctrl1);
                    *ctrl2 = f(*ctrl2);
                    *to = f(*to);
                }
                PathSegment::Close => {}
            }
        }
    }

    pub fn rotate_about(&mut self, origin: Point, radians: f64) {
        let f = |p: Point| p.sub(origin).rotate(radians).add(origin);
        for seg in &mut self.segments {
            match seg {
                PathSegment::MoveTo { to } | PathSegment::LineTo { to } => *to = f(*to),
                PathSegment::QuadTo { ctrl, to } => {
                    *ctrl = f(*ctrl);
                    *to = f(*to);
                }
                PathSegment::CubicTo { ctrl1, ctrl2, to } => {
                    *ctrl1 = f(*ctrl1);
                    *ctrl2 = f(*ctrl2);
                    *to = f(*to);
                }
                PathSegment::Close => {}
            }
        }
    }

    pub fn approx_length(&self) -> f64 {
        let mut total = 0.0;
        for poly in self.flatten(0.15) {
            for w in poly.windows(2) {
                total += w[0].dist(w[1]);
            }
        }
        total
    }
}

fn point_line_dist_sq(p: Point, a: Point, b: Point) -> f64 {
    let ab = b.sub(a);
    let len_sq = ab.len_sq();
    if len_sq <= 1e-12 {
        return p.dist_sq(a);
    }
    let t = (p.sub(a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a.add(ab.scale(t));
    p.dist_sq(proj)
}

fn flatten_quad(p0: Point, p1: Point, p2: Point, tol: f64, depth: u8, out: &mut Vec<Point>) {
    if depth >= 10 || point_line_dist_sq(p1, p0, p2) <= tol * tol {
        out.push(p2);
        return;
    }
    let p01 = p0.lerp(p1, 0.5);
    let p12 = p1.lerp(p2, 0.5);
    let p012 = p01.lerp(p12, 0.5);
    flatten_quad(p0, p01, p012, tol, depth + 1, out);
    flatten_quad(p012, p12, p2, tol, depth + 1, out);
}

fn flatten_cubic(
    p0: Point,
    p1: Point,
    p2: Point,
    p3: Point,
    tol: f64,
    depth: u8,
    out: &mut Vec<Point>,
) {
    let d1 = point_line_dist_sq(p1, p0, p3);
    let d2 = point_line_dist_sq(p2, p0, p3);
    if depth >= 10 || (d1 <= tol * tol && d2 <= tol * tol) {
        out.push(p3);
        return;
    }
    let p01 = p0.lerp(p1, 0.5);
    let p12 = p1.lerp(p2, 0.5);
    let p23 = p2.lerp(p3, 0.5);
    let p012 = p01.lerp(p12, 0.5);
    let p123 = p12.lerp(p23, 0.5);
    let mid = p012.lerp(p123, 0.5);
    flatten_cubic(p0, p01, p012, mid, tol, depth + 1, out);
    flatten_cubic(mid, p123, p23, p3, tol, depth + 1, out);
}

/// An explicit stitch-direction rung across a satin column.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SatinRung {
    pub left: Point,
    pub right: Point,
}

/// Two rails + optional directional rungs defining a true satin column.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SatinRail {
    pub left: BezierPath,
    pub right: BezierPath,
    #[serde(default)]
    pub rungs: Vec<SatinRung>,
}

impl SatinRail {
    /// Build a constant-width satin column along a centerline polyline.
    pub fn from_centerline(points: &[Point], width_mm: f64) -> Self {
        let half = (width_mm * 0.5).max(0.3);
        let mut left_pts = Vec::with_capacity(points.len());
        let mut right_pts = Vec::with_capacity(points.len());
        for i in 0..points.len() {
            let tangent = if points.len() < 2 {
                Point::new(1.0, 0.0)
            } else if i == 0 {
                points[1].sub(points[0]).normalize()
            } else if i + 1 == points.len() {
                points[i].sub(points[i - 1]).normalize()
            } else {
                let t1 = points[i].sub(points[i - 1]).normalize();
                let t2 = points[i + 1].sub(points[i]).normalize();
                let avg = t1.add(t2);
                if avg.len_sq() < 1e-6 {
                    t1
                } else {
                    avg.normalize()
                }
            };
            let n = tangent.perp();
            left_pts.push(points[i].add(n.scale(half)));
            right_pts.push(points[i].sub(n.scale(half)));
        }
        Self {
            left: BezierPath::from_polyline(&left_pts, false),
            right: BezierPath::from_polyline(&right_pts, false),
            rungs: Vec::new(),
        }
    }

    pub fn bounds(&self) -> BBox {
        self.left.bounds().union(self.right.bounds())
    }
}
