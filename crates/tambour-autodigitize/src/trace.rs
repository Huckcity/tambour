//! Connected components, speck cleanup, exact marching-squares contour tracing
//! with hole extraction, contour smoothing, simplification, and cubic Bézier fitting.

use std::collections::{HashMap, VecDeque};
use tambour_model::{BezierPath, PathSegment, Point};

/// Coordinate mapping from working pixel space (`+Y` down) to Tambour mm space (`+Y` up).
#[derive(Debug, Clone, Copy)]
pub struct PixelToMm {
    pub center_x_px: f64,
    pub center_y_px: f64,
    pub mm_per_px: f64,
}

impl PixelToMm {
    #[inline]
    pub fn to_mm(self, px: f64, py: f64) -> Point {
        Point::new(
            (px - self.center_x_px) * self.mm_per_px,
            (self.center_y_px - py) * self.mm_per_px,
        )
    }
}

/// One 4-connected foreground region cropped to its tight pixel bounding box.
#[derive(Debug, Clone)]
pub struct ConnectedRegion {
    pub color_idx: usize,
    pub min_x: usize,
    pub min_y: usize,
    pub width: usize,
    pub height: usize,
    pub pixel_count: usize,
    /// Row-major local binary mask (`width * height`).
    pub mask: Vec<bool>,
}

/// Traced vector geometry for one connected region in millimeter coordinates.
#[derive(Debug, Clone)]
pub struct TracedRegion {
    pub region: ConnectedRegion,
    pub area_mm2: f64,
    /// Outer CCW boundary polyline in mm.
    pub outer_poly: Vec<Point>,
    /// Interior CW hole polylines in mm.
    pub hole_polys: Vec<Vec<Point>>,
    /// Fitted cubic Bézier outer boundary path (CCW, closed).
    pub outer_path: BezierPath,
    /// Fitted cubic Bézier hole paths (CW, closed).
    pub hole_paths: Vec<BezierPath>,
}

/// Remove specks smaller than `min_region_area_mm2` by merging tiny isolated islands
/// into their dominant surrounding neighbor color (or background if isolated).
pub fn remove_specks(
    labels: &mut [i32],
    width: usize,
    height: usize,
    mm_per_px: f64,
    min_region_area_mm2: f64,
) {
    if min_region_area_mm2 <= 0.0 || width == 0 || height == 0 {
        return;
    }
    let px_area = mm_per_px * mm_per_px;
    if px_area <= 0.0 {
        return;
    }
    let min_px = (min_region_area_mm2 / px_area).ceil() as usize;
    if min_px <= 1 {
        return;
    }

    let n = width * height;
    let mut visited = vec![false; n];
    let mut queue = VecDeque::new();
    let mut comp_pixels = Vec::new();

    for _pass in 0..2 {
        visited.fill(false);
        let mut any_merged = false;

        // Track largest component so we never accidentally delete 100% of a tiny image.
        let mut components: Vec<(i32, Vec<usize>)> = Vec::new();
        for start in 0..n {
            let color = labels[start];
            if color < 0 || visited[start] {
                continue;
            }
            visited[start] = true;
            queue.clear();
            comp_pixels.clear();
            queue.push_back(start);

            while let Some(idx) = queue.pop_front() {
                comp_pixels.push(idx);
                let x = idx % width;
                let y = idx / width;
                let nbs = [
                    if x > 0 { Some(idx - 1) } else { None },
                    if x + 1 < width { Some(idx + 1) } else { None },
                    if y > 0 { Some(idx - width) } else { None },
                    if y + 1 < height {
                        Some(idx + width)
                    } else {
                        None
                    },
                ];
                for nb in nbs.into_iter().flatten() {
                    if !visited[nb] && labels[nb] == color {
                        visited[nb] = true;
                        queue.push_back(nb);
                    }
                }
            }
            components.push((color, comp_pixels.clone()));
        }

        if components.is_empty() {
            return;
        }
        let largest_idx = components
            .iter()
            .enumerate()
            .max_by_key(|(_, (_, px))| px.len())
            .map(|(i, _)| i)
            .unwrap_or(0);
        let has_large = components.iter().any(|(_, px)| px.len() >= min_px);

        for (ci, (color, pixels)) in components.into_iter().enumerate() {
            if pixels.len() >= min_px || (!has_large && ci == largest_idx) {
                continue;
            }
            // Tally 4-connected outside neighbors to find dominant surround color.
            let mut fg_counts: HashMap<i32, usize> = HashMap::new();
            let mut bg_count = 0usize;
            let mut fg_total = 0usize;

            for &idx in &pixels {
                let x = idx % width;
                let y = idx / width;
                let nbs = [
                    if x > 0 { Some(idx - 1) } else { None },
                    if x + 1 < width { Some(idx + 1) } else { None },
                    if y > 0 { Some(idx - width) } else { None },
                    if y + 1 < height {
                        Some(idx + width)
                    } else {
                        None
                    },
                ];
                for nb in nbs.into_iter().flatten() {
                    let nc = labels[nb];
                    if nc == color {
                        continue;
                    }
                    if nc < 0 {
                        bg_count += 1;
                    } else {
                        *fg_counts.entry(nc).or_insert(0) += 1;
                        fg_total += 1;
                    }
                }
            }

            let replacement = if fg_total == 0 || bg_count > fg_total * 2 {
                -1
            } else {
                fg_counts
                    .into_iter()
                    .max_by(|(c1, n1), (c2, n2)| n1.cmp(n2).then_with(|| c2.cmp(c1)))
                    .map(|(c, _)| c)
                    .unwrap_or(-1)
            };

            for idx in pixels {
                labels[idx] = replacement;
            }
            any_merged = true;
        }

        if !any_merged {
            break;
        }
    }
}

/// Extract all 4-connected foreground regions from a cleaned label grid.
pub fn extract_connected_regions(
    labels: &[i32],
    width: usize,
    height: usize,
) -> Vec<ConnectedRegion> {
    let n = width * height;
    let mut visited = vec![false; n];
    let mut queue = VecDeque::new();
    let mut coords = Vec::new();
    let mut regions = Vec::new();

    for start in 0..n {
        let color = labels[start];
        if color < 0 || visited[start] {
            continue;
        }
        visited[start] = true;
        queue.clear();
        coords.clear();
        queue.push_back(start);

        let mut min_x = width;
        let mut min_y = height;
        let mut max_x = 0usize;
        let mut max_y = 0usize;

        while let Some(idx) = queue.pop_front() {
            let x = idx % width;
            let y = idx / width;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
            coords.push((x, y));

            let nbs = [
                if x > 0 { Some(idx - 1) } else { None },
                if x + 1 < width { Some(idx + 1) } else { None },
                if y > 0 { Some(idx - width) } else { None },
                if y + 1 < height {
                    Some(idx + width)
                } else {
                    None
                },
            ];
            for nb in nbs.into_iter().flatten() {
                if !visited[nb] && labels[nb] == color {
                    visited[nb] = true;
                    queue.push_back(nb);
                }
            }
        }

        let rw = max_x - min_x + 1;
        let rh = max_y - min_y + 1;
        let mut mask = vec![false; rw * rh];
        for &(x, y) in &coords {
            mask[(y - min_y) * rw + (x - min_x)] = true;
        }

        regions.push(ConnectedRegion {
            color_idx: color as usize,
            min_x,
            min_y,
            width: rw,
            height: rh,
            pixel_count: coords.len(),
            mask,
        });
    }

    regions
}

/// Extract exact closed sub-pixel boundary loops (outer + holes) from a cropped binary
/// mask using 4-connected marching squares. Returned coordinates are in full image pixel space.
pub fn trace_mask_contours(region: &ConnectedRegion) -> Vec<Vec<(f64, f64)>> {
    let pw = region.width + 2;
    let ph = region.height + 2;

    let sample = |gx: usize, gy: usize| -> bool {
        if gx == 0 || gy == 0 || gx > region.width || gy > region.height {
            false
        } else {
            region.mask[(gy - 1) * region.width + (gx - 1)]
        }
    };

    // Edge endpoints indexed in exact doubled local-pixel coordinates so chaining is exact.
    // Every cell edge separates one foreground and one background pixel, so each vertex
    // has out-degree 1 and in-degree 1.
    let mut next_edge: HashMap<(i32, i32), (i32, i32)> = HashMap::new();

    for cy in 0..(ph - 1) {
        for cx in 0..(pw - 1) {
            let tl = u8::from(sample(cx, cy));
            let tr = u8::from(sample(cx + 1, cy));
            let br = u8::from(sample(cx + 1, cy + 1));
            let bl = u8::from(sample(cx, cy + 1));
            let case = (tl << 3) | (tr << 2) | (br << 1) | bl;
            if case == 0 || case == 15 {
                continue;
            }

            let ix = cx as i32;
            let iy = cy as i32;
            let top = (2 * ix, 2 * iy - 1);
            let right = (2 * ix + 1, 2 * iy);
            let bottom = (2 * ix, 2 * iy + 1);
            let left = (2 * ix - 1, 2 * iy);

            // Directed segments keep foreground on the LEFT on screen (Y-down), which maps
            // directly to CCW outer contours and CW hole contours after Y-flip to mm space.
            // Saddle cases 5 and 10 keep foreground separated diagonally (4-connectivity).
            match case {
                1 => {
                    next_edge.insert(bottom, left);
                }
                2 => {
                    next_edge.insert(right, bottom);
                }
                3 => {
                    next_edge.insert(right, left);
                }
                4 => {
                    next_edge.insert(top, right);
                }
                5 => {
                    next_edge.insert(top, right);
                    next_edge.insert(bottom, left);
                }
                6 => {
                    next_edge.insert(top, bottom);
                }
                7 => {
                    next_edge.insert(top, left);
                }
                8 => {
                    next_edge.insert(left, top);
                }
                9 => {
                    next_edge.insert(bottom, top);
                }
                10 => {
                    next_edge.insert(left, top);
                    next_edge.insert(right, bottom);
                }
                11 => {
                    next_edge.insert(right, top);
                }
                12 => {
                    next_edge.insert(left, right);
                }
                13 => {
                    next_edge.insert(bottom, right);
                }
                14 => {
                    next_edge.insert(left, bottom);
                }
                _ => {}
            }
        }
    }

    // Collect keys in deterministic order so loop ordering is reproducible.
    let mut keys: Vec<(i32, i32)> = next_edge.keys().copied().collect();
    keys.sort_unstable();

    let mut loops = Vec::new();
    let ox = region.min_x as f64;
    let oy = region.min_y as f64;

    for start in keys {
        if !next_edge.contains_key(&start) {
            continue;
        }
        let mut raw = Vec::new();
        let mut curr = start;
        while let Some(nxt) = next_edge.remove(&curr) {
            raw.push((ox + f64::from(curr.0) * 0.5, oy + f64::from(curr.1) * 0.5));
            curr = nxt;
            if curr == start {
                break;
            }
        }
        if raw.len() >= 3 {
            loops.push(raw);
        }
    }

    loops
}

fn remove_collinear_points(pts: &[Point], eps_area: f64) -> Vec<Point> {
    let n = pts.len();
    if n <= 3 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];
        let cross = (curr.x - prev.x) * (next.y - curr.y) - (curr.y - prev.y) * (next.x - curr.x);
        if cross.abs() > eps_area {
            out.push(curr);
        }
    }
    if out.len() >= 3 { out } else { pts.to_vec() }
}

/// Trace, smooth, simplify, nest holes, and cubic-Bézier-fit a single connected region.
pub fn trace_region(
    region: ConnectedRegion,
    mapping: PixelToMm,
    smoothing: f64,
    min_hole_area_mm2: f64,
) -> Option<TracedRegion> {
    let raw_loops = trace_mask_contours(&region);
    if raw_loops.is_empty() {
        return None;
    }

    let s = smoothing.clamp(0.0, 1.0);
    let dp_tol_mm = (0.08 + 0.22 * s).max(0.06);
    let fit_err_mm = (0.10 + 0.20 * s).max(0.08);

    let mut mm_loops: Vec<Vec<Point>> = Vec::with_capacity(raw_loops.len());
    for raw in raw_loops {
        let mut pts: Vec<Point> = raw
            .into_iter()
            .map(|(px, py)| mapping.to_mm(px, py))
            .collect();
        if pts.len() < 3 {
            continue;
        }
        let raw_area = signed_area(&pts).abs();
        if raw_area < 0.05 {
            continue;
        }

        // Scale smoothing and simplification gently for small shapes so small details stay crisp.
        let char_len = raw_area.sqrt();
        let local_tol = dp_tol_mm.min(char_len * 0.08).max(0.04);

        if s > 0.05 && pts.len() >= 4 {
            pts = smooth_closed_polyline(&pts, s);
        }
        pts = remove_collinear_points(&pts, 1e-5);
        pts = douglas_peucker_closed(&pts, local_tol);
        if pts.len() >= 3 && signed_area(&pts).abs() >= 0.04 {
            mm_loops.push(pts);
        }
    }

    if mm_loops.is_empty() {
        return None;
    }

    // Nest loops into outer CCW rings + interior CW hole rings.
    // For a single 4-connected region, the largest loop is the unique outer contour and
    // all enclosed loops are interior holes.
    let mut nested = nest_polygons_with_holes(mm_loops);
    if nested.is_empty() {
        return None;
    }
    nested.sort_by(|a, b| signed_area(&b.0).abs().total_cmp(&signed_area(&a.0).abs()));

    let (outer_poly, raw_holes) = nested.remove(0);
    let hole_polys: Vec<Vec<Point>> = raw_holes
        .into_iter()
        .filter(|h| signed_area(h).abs() >= min_hole_area_mm2.max(0.25))
        .collect();

    let outer_area = signed_area(&outer_poly).abs();
    let holes_area: f64 = hole_polys.iter().map(|h| signed_area(h).abs()).sum();
    let area_mm2 = (outer_area - holes_area).max(0.0);

    let outer_path = fit_bezier_path(&outer_poly, true, fit_err_mm);
    let hole_paths = hole_polys
        .iter()
        .map(|h| fit_bezier_path(h, true, fit_err_mm))
        .collect();

    Some(TracedRegion {
        region,
        area_mm2,
        outer_poly,
        hole_polys,
        outer_path,
        hole_paths,
    })
}

/// Signed polygon area (`> 0` for CCW, `< 0` for CW in `+X right, +Y up` coordinates).
pub fn signed_area(pts: &[Point]) -> f64 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        sum += a.x * b.y - b.x * a.y;
    }
    0.5 * sum
}

/// Ensure a closed polygon has CCW winding (`signed_area > 0`).
pub fn ensure_ccw(mut pts: Vec<Point>) -> Vec<Point> {
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    pts
}

/// Ensure a closed polygon has CW winding (`signed_area < 0`).
pub fn ensure_cw(mut pts: Vec<Point>) -> Vec<Point> {
    if signed_area(&pts) > 0.0 {
        pts.reverse();
    }
    pts
}

/// Ray-casting point-in-polygon test.
pub fn point_in_polygon(p: Point, poly: &[Point]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[i];
        let b = poly[j];
        let cond = (a.y > p.y) != (b.y > p.y);
        if cond {
            let x_int = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if p.x < x_int {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Compute a reliable interior/boundary sample point for nesting checks.
fn sample_test_point(poly: &[Point]) -> Point {
    if poly.is_empty() {
        return Point::new(0.0, 0.0);
    }
    // Average of vertices often lies inside; if not (concave), fall back to vertex 0.
    let mut sx = 0.0;
    let mut sy = 0.0;
    for &p in poly {
        sx += p.x;
        sy += p.y;
    }
    let centroid = Point::new(sx / poly.len() as f64, sy / poly.len() as f64);
    if point_in_polygon(centroid, poly) {
        centroid
    } else {
        poly[0]
    }
}

/// Classify a collection of closed loops into `(outer_ccw, Vec<hole_cw>)` pairs using
/// exact containment depth (even depth = outer CCW ring, odd depth = CW hole of its
/// smallest enclosing outer ring).
pub fn nest_polygons_with_holes(mut loops: Vec<Vec<Point>>) -> Vec<(Vec<Point>, Vec<Vec<Point>>)> {
    loops.retain(|p| p.len() >= 3 && signed_area(p).abs() > 1e-6);
    if loops.is_empty() {
        return Vec::new();
    }

    // Sort by descending absolute area so parents always precede children.
    loops.sort_by(|a, b| signed_area(b).abs().total_cmp(&signed_area(a).abs()));

    let m = loops.len();
    let sample_pts: Vec<Point> = loops.iter().map(|l| sample_test_point(l)).collect();
    let mut parent: Vec<Option<usize>> = vec![None; m];
    let mut depth = vec![0usize; m];

    for i in 0..m {
        // Check from smallest larger loop upwards; the first enclosing loop is the immediate parent.
        let test_pt = sample_pts[i];
        let mut enclosing = None;
        for j in (0..i).rev() {
            if point_in_polygon(test_pt, &loops[j]) {
                enclosing = Some(j);
                break;
            }
        }
        parent[i] = enclosing;
        if let Some(p) = enclosing {
            depth[i] = depth[p] + 1;
        }
    }

    let mut outer_map: HashMap<usize, usize> = HashMap::new();
    let mut result: Vec<(Vec<Point>, Vec<Vec<Point>>)> = Vec::new();

    for (i, poly) in loops.into_iter().enumerate() {
        if depth[i].is_multiple_of(2) {
            let idx = result.len();
            outer_map.insert(i, idx);
            result.push((ensure_ccw(poly), Vec::new()));
        } else if let Some(p) = parent[i]
            && let Some(&res_idx) = outer_map.get(&p)
        {
            result[res_idx].1.push(ensure_cw(poly));
        }
    }

    result
}

/// Corner-preserving Taubin (λ/μ) smoothing + selective Chaikin corner-cutting on a
/// closed contour so pixel staircases turn into silky curves without shrinking shapes.
pub fn smooth_closed_polyline(pts: &[Point], smoothing: f64) -> Vec<Point> {
    let n = pts.len();
    if n < 4 {
        return pts.to_vec();
    }

    let s = smoothing.clamp(0.0, 1.0);
    let iterations = if s >= 0.7 {
        3
    } else if s >= 0.35 {
        2
    } else {
        1
    };

    // Taubin λ/μ coefficients prevent volume shrinkage while damping pixel jitter.
    let lambda = 0.38 * s;
    let mu = -0.40 * s;
    let mut cur = pts.to_vec();
    let mut tmp = vec![Point::default(); n];

    for _ in 0..iterations {
        taubin_step_closed(&cur, &mut tmp, lambda);
        taubin_step_closed(&tmp, &mut cur, mu);
    }

    // One pass of selective Chaikin corner-cutting on smooth bends (preserve sharp corners > 48°).
    if s >= 0.45 && cur.len() < 800 {
        cur = selective_chaikin_closed(&cur, 48.0_f64.to_radians());
    }

    cur
}

fn taubin_step_closed(src: &[Point], dst: &mut [Point], factor: f64) {
    let n = src.len();
    for i in 0..n {
        let prev = src[(i + n - 1) % n];
        let curr = src[i];
        let next = src[(i + 1) % n];
        let d1 = curr.dist(prev);
        let d2 = next.dist(curr);
        if d1 <= 1e-9 || d2 <= 1e-9 {
            dst[i] = curr;
            continue;
        }
        let v1 = curr.sub(prev).scale(1.0 / d1);
        let v2 = next.sub(curr).scale(1.0 / d2);
        // Preserve crisp corners (turning angle > ~65°).
        if v1.dot(v2) < 0.42 {
            dst[i] = curr;
        } else {
            // Equalize neighbor arm lengths to min(d1, d2) so long straight edges adjacent
            // to short segments can never bulge or overshoot.
            let arm = d1.min(d2);
            let p_prev = curr.sub(v1.scale(arm));
            let p_next = curr.add(v2.scale(arm));
            let avg = p_prev.lerp(p_next, 0.5);
            dst[i] = curr.add(avg.sub(curr).scale(factor));
        }
    }
}

fn selective_chaikin_closed(pts: &[Point], corner_rad: f64) -> Vec<Point> {
    let n = pts.len();
    if n < 4 {
        return pts.to_vec();
    }
    let cos_thresh = corner_rad.cos();
    let mut is_corner = vec![false; n];
    let mut edge_lens = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];
        let d1 = curr.dist(prev);
        let d2 = next.dist(curr);
        edge_lens.push(d2);
        if d1 > 1e-6 && d2 > 1e-6 {
            let v1 = curr.sub(prev).scale(1.0 / d1);
            let v2 = next.sub(curr).scale(1.0 / d2);
            if v1.dot(v2) < cos_thresh {
                is_corner[i] = true;
            }
        }
    }
    edge_lens.sort_by(f64::total_cmp);
    let max_cut = (edge_lens[edge_lens.len() / 2] * 1.5).max(0.2);

    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let len = a.dist(b);
        if len <= 1e-9 {
            continue;
        }
        let frac = (max_cut / len).min(0.25);
        if is_corner[i] {
            out.push(a);
            if !is_corner[(i + 1) % n] {
                out.push(a.lerp(b, 1.0 - frac));
            }
        } else if is_corner[(i + 1) % n] {
            out.push(a.lerp(b, frac));
        } else {
            out.push(a.lerp(b, frac));
            out.push(a.lerp(b, 1.0 - frac));
        }
    }
    out
}

/// Endpoint-pinned Taubin smoothing for open polylines (used for skeletons & satin rails).
pub fn smooth_open_polyline(pts: &[Point], smoothing: f64) -> Vec<Point> {
    let n = pts.len();
    if n <= 2 {
        return pts.to_vec();
    }
    let s = smoothing.clamp(0.0, 1.0);
    if s <= 0.05 {
        return pts.to_vec();
    }
    let passes = if s >= 0.6 { 2 } else { 1 };
    let lambda = 0.35 * s;
    let mu = -0.36 * s;

    let mut cur = pts.to_vec();
    let mut tmp = cur.clone();

    let step_open = |src: &[Point], dst: &mut [Point], factor: f64| {
        dst[0] = src[0];
        dst[n - 1] = src[n - 1];
        for i in 1..(n - 1) {
            let d1 = src[i].dist(src[i - 1]);
            let d2 = src[i + 1].dist(src[i]);
            if d1 <= 1e-9 || d2 <= 1e-9 {
                dst[i] = src[i];
                continue;
            }
            let arm = d1.min(d2);
            let p_prev = src[i].add(src[i - 1].sub(src[i]).scale(arm / d1));
            let p_next = src[i].add(src[i + 1].sub(src[i]).scale(arm / d2));
            let avg = p_prev.lerp(p_next, 0.5);
            dst[i] = src[i].add(avg.sub(src[i]).scale(factor));
        }
    };

    for _ in 0..passes {
        step_open(&cur, &mut tmp, lambda);
        step_open(&tmp, &mut cur, mu);
    }

    cur
}

/// Douglas-Peucker simplification for an open polyline.
pub fn douglas_peucker_open(pts: &[Point], tol: f64) -> Vec<Point> {
    if pts.len() <= 2 || tol <= 0.0 {
        return pts.to_vec();
    }
    let tol_sq = tol * tol;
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
        let mut best_i = start;
        let mut best_d2 = -1.0;

        for (i, &p) in pts.iter().enumerate().take(end).skip(start + 1) {
            let d2 = point_segment_dist_sq(p, a, b);
            if d2 > best_d2 {
                best_d2 = d2;
                best_i = i;
            }
        }

        if best_d2 > tol_sq {
            keep[best_i] = true;
            stack.push((start, best_i));
            stack.push((best_i, end));
        }
    }

    pts.iter()
        .enumerate()
        .filter_map(|(i, &p)| keep[i].then_some(p))
        .collect()
}

/// Closed-loop-aware Douglas-Peucker simplification (splits at the farthest antipodal
/// vertex pair so there is never an artificial seam kink at index 0).
pub fn douglas_peucker_closed(pts: &[Point], tol: f64) -> Vec<Point> {
    let n = pts.len();
    if n <= 4 || tol <= 0.0 {
        return pts.to_vec();
    }

    // Find the vertex farthest from vertex 0, then the vertex farthest from that one.
    let mut i0 = 0usize;
    let mut max_d2 = -1.0;
    for (i, &p) in pts.iter().enumerate() {
        let d2 = p.dist_sq(pts[0]);
        if d2 > max_d2 {
            max_d2 = d2;
            i0 = i;
        }
    }
    let mut i1 = i0;
    max_d2 = -1.0;
    for (i, &p) in pts.iter().enumerate() {
        let d2 = p.dist_sq(pts[i0]);
        if d2 > max_d2 {
            max_d2 = d2;
            i1 = i;
        }
    }
    if i0 == i1 {
        return pts.to_vec();
    }

    let mut half1 = Vec::new();
    let mut idx = i0;
    loop {
        half1.push(pts[idx]);
        if idx == i1 {
            break;
        }
        idx = (idx + 1) % n;
    }

    let mut half2 = Vec::new();
    idx = i1;
    loop {
        half2.push(pts[idx]);
        if idx == i0 {
            break;
        }
        idx = (idx + 1) % n;
    }

    let s1 = douglas_peucker_open(&half1, tol);
    let s2 = douglas_peucker_open(&half2, tol);

    let mut out = Vec::with_capacity(s1.len() + s2.len());
    out.extend_from_slice(&s1);
    if s2.len() > 2 {
        out.extend_from_slice(&s2[1..(s2.len() - 1)]);
    }

    if out.len() >= 3 { out } else { pts.to_vec() }
}

#[inline]
fn point_segment_dist_sq(p: Point, a: Point, b: Point) -> f64 {
    let ab = b.sub(a);
    let l2 = ab.len_sq();
    if l2 <= 1e-12 {
        return p.dist_sq(a);
    }
    let t = (p.sub(a).dot(ab) / l2).clamp(0.0, 1.0);
    let proj = a.add(ab.scale(t));
    p.dist_sq(proj)
}

/// Philip Schneider-style least-squares cubic Bézier curve fitting for closed or open
/// polylines, preserving crisp corners and converting straight edges cleanly to `LineTo`.
pub fn fit_bezier_path(pts: &[Point], closed: bool, max_error_mm: f64) -> BezierPath {
    let clean = dedupe_consecutive(pts, 1e-4, closed);
    if clean.is_empty() {
        return BezierPath::new(closed);
    }
    if clean.len() == 1 {
        let mut p = BezierPath::new(false);
        p.segments.push(PathSegment::MoveTo { to: clean[0] });
        return p;
    }
    if clean.len() == 2 {
        return BezierPath::from_polyline(&clean, false);
    }

    let error_tol = max_error_mm.clamp(0.03, 2.0);
    let error_sq = error_tol * error_tol;
    let corner_cos = 42.0_f64.to_radians().cos();

    let mut path = BezierPath::new(closed);

    if closed {
        let n = clean.len();
        let mut corners = Vec::new();
        for i in 0..n {
            let prev = clean[(i + n - 1) % n];
            let curr = clean[i];
            let next = clean[(i + 1) % n];
            let v1 = curr.sub(prev).normalize();
            let v2 = next.sub(curr).normalize();
            if v1.dot(v2) < corner_cos {
                corners.push(i);
            }
        }

        if corners.is_empty() {
            // Smooth closed loop with no sharp corners (e.g. circle/ellipse):
            // split into 4 balanced spans with shared smooth C1 tangents across joins.
            let step = (n / 4).max(1);
            let mut splits = vec![0usize];
            let mut pos = step;
            while pos + step / 2 < n && splits.len() < 4 {
                splits.push(pos);
                pos += step;
            }
            path.segments.push(PathSegment::MoveTo { to: clean[0] });
            for s_idx in 0..splits.len() {
                let start = splits[s_idx];
                let end = splits[(s_idx + 1) % splits.len()];
                let mut chain = Vec::new();
                let mut k = start;
                loop {
                    chain.push(clean[k]);
                    if k == end && chain.len() > 1 {
                        break;
                    }
                    k = (k + 1) % n;
                    if chain.len() > n + 1 {
                        break;
                    }
                }
                let t1 = smooth_closed_tangent(&clean, start);
                let t2 = smooth_closed_tangent(&clean, end).scale(-1.0);
                fit_chain_into_path(&chain, t1, t2, error_sq, 0, &mut path);
            }
            path.segments.push(PathSegment::Close);
            return path;
        }

        // Split closed loop at detected sharp corners.
        let first_corner = corners[0];
        path.segments.push(PathSegment::MoveTo {
            to: clean[first_corner],
        });
        for c_idx in 0..corners.len() {
            let start = corners[c_idx];
            let end = corners[(c_idx + 1) % corners.len()];
            let mut chain = Vec::new();
            let mut k = start;
            loop {
                chain.push(clean[k]);
                if k == end && chain.len() > 1 {
                    break;
                }
                k = (k + 1) % n;
                if chain.len() > n + 1 {
                    break;
                }
            }
            let t1 = left_tangent(&chain);
            let t2 = right_tangent(&chain);
            fit_chain_into_path(&chain, t1, t2, error_sq, 0, &mut path);
        }
        path.segments.push(PathSegment::Close);
        path
    } else {
        let n = clean.len();
        let mut splits = vec![0usize];
        for i in 1..(n - 1) {
            let v1 = clean[i].sub(clean[i - 1]).normalize();
            let v2 = clean[i + 1].sub(clean[i]).normalize();
            if v1.dot(v2) < corner_cos {
                splits.push(i);
            }
        }
        splits.push(n - 1);

        path.segments.push(PathSegment::MoveTo { to: clean[0] });
        for win in splits.windows(2) {
            let chain = &clean[win[0]..=win[1]];
            let t1 = left_tangent(chain);
            let t2 = right_tangent(chain);
            fit_chain_into_path(chain, t1, t2, error_sq, 0, &mut path);
        }
        path
    }
}

fn dedupe_consecutive(pts: &[Point], eps: f64, closed: bool) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for &p in pts {
        if !p.is_finite() {
            continue;
        }
        if out.last().is_none_or(|&prev| prev.dist(p) > eps) {
            out.push(p);
        }
    }
    if closed && out.len() >= 2 && out[0].dist(out[out.len() - 1]) <= eps {
        out.pop();
    }
    out
}

fn smooth_closed_tangent(pts: &[Point], idx: usize) -> Point {
    let n = pts.len();
    let prev = pts[(idx + n - 1) % n];
    let next = pts[(idx + 1) % n];
    let d = next.sub(prev);
    if d.len_sq() <= 1e-12 {
        pts[(idx + 1) % n].sub(pts[idx]).normalize()
    } else {
        d.normalize()
    }
}

fn left_tangent(chain: &[Point]) -> Point {
    if chain.len() < 2 {
        return Point::new(1.0, 0.0);
    }
    chain[1].sub(chain[0]).normalize()
}

fn right_tangent(chain: &[Point]) -> Point {
    let n = chain.len();
    if n < 2 {
        return Point::new(-1.0, 0.0);
    }
    chain[n - 2].sub(chain[n - 1]).normalize()
}

fn center_tangent(chain: &[Point], center: usize) -> Point {
    let v1 = chain[center - 1].sub(chain[center]);
    let v2 = chain[center].sub(chain[center + 1]);
    let avg = v1.add(v2).scale(0.5);
    if avg.len_sq() <= 1e-12 {
        v1.normalize()
    } else {
        avg.normalize()
    }
}

/// Fit one smooth point chain using Schneider's least-squares cubic Bézier fitter.
fn fit_chain_into_path(
    d: &[Point],
    t_hat1: Point,
    t_hat2: Point,
    error_sq: f64,
    depth: u8,
    out: &mut BezierPath,
) {
    let n = d.len();
    if n < 2 {
        return;
    }
    let first = d[0];
    let last = d[n - 1];

    if n == 2 {
        out.segments.push(PathSegment::LineTo { to: last });
        return;
    }

    // Fast straight-segment shortcut: keep straight edges as exact `LineTo`.
    let max_line_d2 = d[1..(n - 1)]
        .iter()
        .map(|&p| point_segment_dist_sq(p, first, last))
        .fold(0.0f64, f64::max);
    if max_line_d2 <= error_sq * 0.25 {
        out.segments.push(PathSegment::LineTo { to: last });
        return;
    }

    let mut u = chord_length_parameterize(d);
    let mut bez = generate_bezier(d, &u, t_hat1, t_hat2);
    let (mut max_err_sq, mut split_idx) = compute_max_error(d, bez, &u);

    if max_err_sq <= error_sq {
        emit_cubic_safe(bez, out);
        return;
    }

    // Try Newton-Raphson reparameterization if close to tolerance.
    if max_err_sq < error_sq * 4.0 {
        for _ in 0..4 {
            let u_prime = reparameterize(d, &u, bez);
            let candidate = generate_bezier(d, &u_prime, t_hat1, t_hat2);
            let (err_sq, s_idx) = compute_max_error(d, candidate, &u_prime);
            if err_sq < max_err_sq {
                u = u_prime;
                bez = candidate;
                max_err_sq = err_sq;
                split_idx = s_idx;
            }
            if max_err_sq <= error_sq {
                emit_cubic_safe(bez, out);
                return;
            }
        }
    }

    // Split recursively at the maximum error sample if depth permits.
    if depth < 8 && split_idx > 0 && split_idx + 1 < n {
        let t_center = center_tangent(d, split_idx);
        fit_chain_into_path(&d[..=split_idx], t_hat1, t_center, error_sq, depth + 1, out);
        fit_chain_into_path(
            &d[split_idx..],
            t_center.scale(-1.0),
            t_hat2,
            error_sq,
            depth + 1,
            out,
        );
    } else if max_err_sq <= error_sq * 4.0 {
        emit_cubic_safe(bez, out);
    } else {
        for &p in &d[1..] {
            if p.is_finite() {
                out.segments.push(PathSegment::LineTo { to: p });
            }
        }
    }
}

fn emit_cubic_safe(bez: [Point; 4], out: &mut BezierPath) {
    if bez.iter().all(|p| p.is_finite()) {
        out.segments.push(PathSegment::CubicTo {
            ctrl1: bez[1],
            ctrl2: bez[2],
            to: bez[3],
        });
    } else if bez[3].is_finite() {
        out.segments.push(PathSegment::LineTo { to: bez[3] });
    }
}

fn chord_length_parameterize(d: &[Point]) -> Vec<f64> {
    let mut u = vec![0.0f64; d.len()];
    for i in 1..d.len() {
        u[i] = u[i - 1] + d[i].dist(d[i - 1]);
    }
    let total = u[d.len() - 1];
    if total > 1e-12 {
        for v in &mut u {
            *v /= total;
        }
    } else {
        let denom = (d.len() - 1).max(1) as f64;
        for (i, v) in u.iter_mut().enumerate() {
            *v = i as f64 / denom;
        }
    }
    u
}

fn generate_bezier(d: &[Point], u: &[f64], t_hat1: Point, t_hat2: Point) -> [Point; 4] {
    let first = d[0];
    let last = d[d.len() - 1];

    let mut c00 = 0.0;
    let mut c01 = 0.0;
    let mut c11 = 0.0;
    let mut x0 = 0.0;
    let mut x1 = 0.0;

    for (i, &pt) in d.iter().enumerate() {
        let t = u[i];
        let mt = 1.0 - t;
        let b0 = mt * mt * mt;
        let b1 = 3.0 * mt * mt * t;
        let b2 = 3.0 * mt * t * t;
        let b3 = t * t * t;

        let a1 = t_hat1.scale(b1);
        let a2 = t_hat2.scale(b2);

        c00 += a1.dot(a1);
        c01 += a1.dot(a2);
        c11 += a2.dot(a2);

        let base = first.scale(b0 + b1).add(last.scale(b2 + b3));
        let diff = pt.sub(base);
        x0 += a1.dot(diff);
        x1 += a2.dot(diff);
    }

    let det_c0_c1 = c00 * c11 - c01 * c01;
    let det_c0_x = c00 * x1 - c01 * x0;
    let det_x_c1 = x0 * c11 - x1 * c01;

    let (alpha_l, alpha_r) = if det_c0_c1.abs() > 1e-12 {
        (det_x_c1 / det_c0_c1, det_c0_x / det_c0_c1)
    } else {
        (0.0, 0.0)
    };

    let seg_len = first.dist(last);
    let epsilon = 1e-6 * seg_len;
    let max_handle = seg_len * 0.85;

    let (a_l, a_r) =
        if alpha_l < epsilon || alpha_r < epsilon || alpha_l > max_handle || alpha_r > max_handle {
            let fallback = seg_len / 3.0;
            (fallback, fallback)
        } else {
            (alpha_l, alpha_r)
        };

    [
        first,
        first.add(t_hat1.scale(a_l)),
        last.add(t_hat2.scale(a_r)),
        last,
    ]
}

#[inline]
fn eval_cubic(bez: [Point; 4], t: f64) -> Point {
    let mt = 1.0 - t;
    let mt2 = mt * mt;
    let t2 = t * t;
    Point::new(
        mt2 * mt * bez[0].x
            + 3.0 * mt2 * t * bez[1].x
            + 3.0 * mt * t2 * bez[2].x
            + t2 * t * bez[3].x,
        mt2 * mt * bez[0].y
            + 3.0 * mt2 * t * bez[1].y
            + 3.0 * mt * t2 * bez[2].y
            + t2 * t * bez[3].y,
    )
}

#[inline]
fn eval_cubic_deriv1(bez: [Point; 4], t: f64) -> Point {
    let mt = 1.0 - t;
    let d0 = bez[1].sub(bez[0]);
    let d1 = bez[2].sub(bez[1]);
    let d2 = bez[3].sub(bez[2]);
    d0.scale(3.0 * mt * mt)
        .add(d1.scale(6.0 * mt * t))
        .add(d2.scale(3.0 * t * t))
}

#[inline]
fn eval_cubic_deriv2(bez: [Point; 4], t: f64) -> Point {
    let mt = 1.0 - t;
    let dd0 = bez[2].sub(bez[1].scale(2.0)).add(bez[0]);
    let dd1 = bez[3].sub(bez[2].scale(2.0)).add(bez[1]);
    dd0.scale(6.0 * mt).add(dd1.scale(6.0 * t))
}

fn reparameterize(d: &[Point], u: &[f64], bez: [Point; 4]) -> Vec<f64> {
    let mut out = Vec::with_capacity(u.len());
    for (i, &ui) in u.iter().enumerate() {
        let q = eval_cubic(bez, ui);
        let q1 = eval_cubic_deriv1(bez, ui);
        let q2 = eval_cubic_deriv2(bez, ui);
        let diff = q.sub(d[i]);
        let num = diff.dot(q1);
        let den = q1.dot(q1) + diff.dot(q2);
        let next = if den.abs() > 1e-12 {
            (ui - num / den).clamp(0.0, 1.0)
        } else {
            ui
        };
        out.push(next);
    }
    if let Some(first) = out.first_mut() {
        *first = 0.0;
    }
    if let Some(last) = out.last_mut() {
        *last = 1.0;
    }
    out
}

fn compute_max_error(d: &[Point], bez: [Point; 4], u: &[f64]) -> (f64, usize) {
    let mut max_d2 = 0.0;
    let mut split = d.len() / 2;
    for i in 1..(d.len() - 1) {
        let p = eval_cubic(bez, u[i]);
        let d2 = p.dist_sq(d[i]);
        if d2 > max_d2 {
            max_d2 = d2;
            split = i;
        }
    }
    (max_d2, split)
}
