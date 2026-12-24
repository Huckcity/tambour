//! Intelligent embroidery stitch-type classification via 2D Euclidean distance
//! transform, Zhang-Suen medial-axis thinning, satin rail synthesis, fabric presets,
//! optional outlines, and back-to-front color-grouped sequencing.

use std::collections::{HashMap, HashSet};
use tambour_model::{
    AutoDigitizeOptions, BBox, BezierPath, FabricType, FillPattern, ObjectGeometry, PathSegment,
    Point, RunStyle, SatinRail, SatinRung, StitchObject, StitchParams, ThreadColor, UnderlayKind,
};

use crate::color::outline_thread_for_brand;
use crate::trace::{
    ConnectedRegion, PixelToMm, TracedRegion, douglas_peucker_open, fit_bezier_path,
    smooth_open_polyline,
};

/// Curated tatami stitch angle palette so adjacent color regions catch light differently
/// and cancel fabric pull distortion.
pub const FILL_ANGLE_PALETTE: [f64; 6] = [15.0, 75.0, 135.0, 45.0, 105.0, 165.0];

/// Thin-stroke threshold below which a region compiles as a `TripleBean` centerline run.
const RUN_MAX_MEDIAN_WIDTH_MM: f64 = 1.1;

/// Minimum elongation ratio required to classify an unbranched narrow region as a Satin column.
const SATIN_MIN_ASPECT_RATIO: f64 = 2.2;

/// Geometric thickness & skeleton profile of one foreground region.
#[derive(Debug, Clone)]
pub struct RegionShapeMetrics {
    pub median_width_mm: f64,
    pub max_width_mm: f64,
    pub aspect_ratio: f64,
    pub branch_junctions: usize,
    /// Centerline paths in mm (`(points, closed)`).
    pub skeleton_paths: Vec<(Vec<Point>, bool)>,
    /// Local EDT half-width (in mm) along the longest skeleton path.
    pub primary_half_widths_mm: Vec<f64>,
}

/// Exact O(W·H) 2D squared Euclidean Distance Transform (Felzenszwalb & Huttenlocher 2012)
/// over a cropped binary mask padded with 1 background pixel on every side.
pub fn euclidean_distance_transform_sq(mask: &[bool], w: usize, h: usize) -> Vec<f64> {
    if w == 0 || h == 0 {
        return Vec::new();
    }
    const INF: f64 = 1e15;
    let pw = w + 2;
    let ph = h + 2;

    let mut grid = vec![0.0f64; pw * ph];
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] {
                grid[(y + 1) * pw + (x + 1)] = INF;
            }
        }
    }

    // Pass 1: 1D squared EDT along each row.
    let mut row_in = vec![0.0f64; pw];
    let mut row_out = vec![0.0f64; pw];
    let mut v = vec![0usize; pw.max(ph)];
    let mut z = vec![0.0f64; pw.max(ph) + 1];

    for y in 0..ph {
        row_in.copy_from_slice(&grid[y * pw..(y + 1) * pw]);
        edt_1d(&row_in, &mut row_out, &mut v, &mut z);
        grid[y * pw..(y + 1) * pw].copy_from_slice(&row_out);
    }

    // Pass 2: 1D squared EDT along each column.
    let mut col_in = vec![0.0f64; ph];
    let mut col_out = vec![0.0f64; ph];
    for x in 0..pw {
        for y in 0..ph {
            col_in[y] = grid[y * pw + x];
        }
        edt_1d(&col_in, &mut col_out, &mut v, &mut z);
        for y in 0..ph {
            grid[y * pw + x] = col_out[y];
        }
    }

    // Extract inner w × h result.
    let mut out = vec![0.0f64; w * h];
    for y in 0..h {
        for x in 0..w {
            out[y * w + x] = grid[(y + 1) * pw + (x + 1)];
        }
    }
    out
}

/// 1D squared Euclidean distance transform via parabolic lower envelope.
fn edt_1d(f: &[f64], out: &mut [f64], v: &mut [usize], z: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;

    for q in 1..n {
        let fq = f[q];
        loop {
            let vk = v[k];
            let s = ((fq + (q * q) as f64) - (f[vk] + (vk * vk) as f64))
                / (2.0 * (q as f64 - vk as f64));
            if s <= z[k] {
                if k == 0 {
                    v[0] = q;
                    z[0] = f64::NEG_INFINITY;
                    z[1] = f64::INFINITY;
                    break;
                }
                k -= 1;
            } else {
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f64::INFINITY;
                break;
            }
        }
    }

    k = 0;
    for (q, dst) in out.iter_mut().enumerate().take(n) {
        let qf = q as f64;
        while z[k + 1] < qf {
            k += 1;
        }
        let d = qf - v[k] as f64;
        *dst = d * d + f[v[k]];
    }
}

/// Zhang-Suen morphological thinning producing a 1-pixel 8-connected topological skeleton.
pub fn zhang_suen_thin(mask: &[bool], w: usize, h: usize) -> Vec<bool> {
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let pw = w + 2;
    let ph = h + 2;
    let mut img = vec![0u8; pw * ph];
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] {
                img[(y + 1) * pw + (x + 1)] = 1;
            }
        }
    }

    let mut to_clear = Vec::new();
    let max_iters = w.max(h) + 2;

    for _ in 0..max_iters {
        let mut changed = false;

        for step in 0..2 {
            to_clear.clear();
            for y in 1..=h {
                let row = y * pw;
                let prev_row = (y - 1) * pw;
                let next_row = (y + 1) * pw;
                for x in 1..=w {
                    if img[row + x] == 0 {
                        continue;
                    }
                    let p2 = img[prev_row + x];
                    let p3 = img[prev_row + x + 1];
                    let p4 = img[row + x + 1];
                    let p5 = img[next_row + x + 1];
                    let p6 = img[next_row + x];
                    let p7 = img[next_row + x - 1];
                    let p8 = img[row + x - 1];
                    let p9 = img[prev_row + x - 1];

                    let b = p2 + p3 + p4 + p5 + p6 + p7 + p8 + p9;
                    if !(2..=6).contains(&b) {
                        continue;
                    }

                    let transitions = u8::from(p2 == 0 && p3 == 1)
                        + u8::from(p3 == 0 && p4 == 1)
                        + u8::from(p4 == 0 && p5 == 1)
                        + u8::from(p5 == 0 && p6 == 1)
                        + u8::from(p6 == 0 && p7 == 1)
                        + u8::from(p7 == 0 && p8 == 1)
                        + u8::from(p8 == 0 && p9 == 1)
                        + u8::from(p9 == 0 && p2 == 1);
                    if transitions != 1 {
                        continue;
                    }

                    let cond = if step == 0 {
                        (p2 & p4 & p6) == 0 && (p4 & p6 & p8) == 0
                    } else {
                        (p2 & p4 & p8) == 0 && (p2 & p6 & p8) == 0
                    };
                    if cond {
                        to_clear.push(row + x);
                    }
                }
            }
            if !to_clear.is_empty() {
                changed = true;
                for &idx in &to_clear {
                    img[idx] = 0;
                }
            }
        }

        if !changed {
            break;
        }
    }

    // Remove redundant 90° diagonal staircase elbows in-place (preserving 8-connectivity
    // of the 3x3 neighborhood) so curved skeletons have clean degree-2 chains without
    // spurious 3-pixel triangle junctions.
    for y in 1..=h {
        let row = y * pw;
        let prev_row = (y - 1) * pw;
        let next_row = (y + 1) * pw;
        for x in 1..=w {
            if img[row + x] == 0 {
                continue;
            }
            let n = img[prev_row + x] != 0;
            let ne = img[prev_row + x + 1] != 0;
            let e = img[row + x + 1] != 0;
            let se = img[next_row + x + 1] != 0;
            let s = img[next_row + x] != 0;
            let sw = img[next_row + x - 1] != 0;
            let west = img[row + x - 1] != 0;
            let nw = img[prev_row + x - 1] != 0;

            let is_elbow =
                (n && e && !sw) || (e && s && !nw) || (s && west && !ne) || (west && n && !se);
            if !is_elbow {
                continue;
            }

            // Verify the 8-neighborhood stays a single 8-connected component without center.
            let ring = [n, ne, e, se, s, sw, west, nw];
            let count = ring.iter().filter(|&&b| b).count();
            if count < 2 {
                continue;
            }
            // Count 0->1 transitions around the 8-ring, treating diagonal corner gaps
            // across occupied 4-neighbors as connected in 8-connectivity: specifically,
            // removing the center preserves 8-connectivity iff the induced subgraph on
            // occupied 8-neighbors is connected.
            if neighborhood_is_8_connected(ring) {
                img[row + x] = 0;
            }
        }
    }

    let mut out = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            out[y * w + x] = img[(y + 1) * pw + (x + 1)] != 0;
        }
    }
    out
}

/// Check whether the occupied pixels among the 8 ring neighbors `[N, NE, E, SE, S, SW, W, NW]`
/// form a single 8-connected component (so removing the center pixel preserves topology).
fn neighborhood_is_8_connected(ring: [bool; 8]) -> bool {
    // Coordinates of the 8 neighbors around (0, 0).
    const COORDS: [(i8, i8); 8] = [
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
    ];
    let Some(first) = ring.iter().position(|&b| b) else {
        return false;
    };
    let mut visited = [false; 8];
    let mut stack = [0usize; 8];
    let mut top = 1usize;
    stack[0] = first;
    visited[first] = true;
    let mut reached = 1usize;

    while top > 0 {
        top -= 1;
        let u = stack[top];
        let (ux, uy) = COORDS[u];
        for v in 0..8 {
            if ring[v] && !visited[v] {
                let (vx, vy) = COORDS[v];
                if (ux - vx).abs() <= 1 && (uy - vy).abs() <= 1 {
                    visited[v] = true;
                    stack[top] = v;
                    top += 1;
                    reached += 1;
                }
            }
        }
    }

    let total = ring.iter().filter(|&&b| b).count();
    reached == total
}

/// Measure region thickness, PCA elongation, and trace pruned medial-axis centerlines.
pub fn analyze_region_shape(
    region: &ConnectedRegion,
    mapping: PixelToMm,
    smoothing: f64,
) -> RegionShapeMetrics {
    let w = region.width;
    let h = region.height;
    let edt_sq = euclidean_distance_transform_sq(&region.mask, w, h);
    let skel = zhang_suen_thin(&region.mask, w, h);

    // Collect skeleton nodes and map `(x, y) -> node_idx`.
    let mut node_coords: Vec<(usize, usize)> = Vec::new();
    let mut coord_to_node: HashMap<(usize, usize), usize> = HashMap::new();
    for y in 0..h {
        for x in 0..w {
            if skel[y * w + x] {
                let id = node_coords.len();
                node_coords.push((x, y));
                coord_to_node.insert((x, y), id);
            }
        }
    }

    // Fallback if thinning completely eroded a tiny speck.
    if node_coords.is_empty() {
        let mut best_d2 = 0.0f64;
        let mut best_xy = (w / 2, h / 2);
        for y in 0..h {
            for x in 0..w {
                if region.mask[y * w + x] && edt_sq[y * w + x] >= best_d2 {
                    best_d2 = edt_sq[y * w + x];
                    best_xy = (x, y);
                }
            }
        }
        node_coords.push(best_xy);
        coord_to_node.insert(best_xy, 0);
    }

    let n_nodes = node_coords.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n_nodes];
    const OFFSETS: [(isize, isize); 8] = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];

    for (u, &(x, y)) in node_coords.iter().enumerate() {
        for (dx, dy) in OFFSETS {
            let nx = x as isize + dx;
            let ny = y as isize + dy;
            if nx >= 0
                && ny >= 0
                && (nx as usize) < w
                && (ny as usize) < h
                && let Some(&v) = coord_to_node.get(&(nx as usize, ny as usize))
            {
                adj[u].push(v);
            }
        }
    }

    // Prune short corner spurs (e.g. tiny 45° whiskers at rectangle corners) so clean
    // elongated bars reduce to a single unbranched centerline.
    let mut active = vec![true; n_nodes];
    prune_skeleton_spurs(&node_coords, &adj, &edt_sq, w, &mut active);

    // Compute local EDT diameter along active skeleton pixels.
    let mut widths_mm: Vec<f64> = Vec::new();
    for (u, &(x, y)) in node_coords.iter().enumerate() {
        if !active[u] {
            continue;
        }
        let d = edt_sq[y * w + x].sqrt();
        let full_px = (2.0 * d - 0.5).max(1.0);
        widths_mm.push(full_px * mapping.mm_per_px);
    }
    if widths_mm.is_empty() {
        let max_d = edt_sq.iter().copied().fold(1.0f64, f64::max).sqrt();
        widths_mm.push((2.0 * max_d - 0.5).max(1.0) * mapping.mm_per_px);
    }
    widths_mm.sort_by(f64::total_cmp);

    let median_width_mm = widths_mm[widths_mm.len() / 2];
    let p90_idx = ((widths_mm.len() as f64 * 0.92).floor() as usize).min(widths_mm.len() - 1);
    let max_width_mm = widths_mm[p90_idx];

    // Count true active branch junctions (degree >= 3 among active neighbors, deduplicating
    // tight 2x2 pixel clusters of junction pixels).
    let active_deg = |u: usize| -> usize { adj[u].iter().filter(|&&v| active[v]).count() };
    let mut branch_junctions = 0usize;
    let mut visited_junc = vec![false; n_nodes];
    for u in 0..n_nodes {
        if active[u] && !visited_junc[u] && active_deg(u) >= 3 {
            branch_junctions += 1;
            visited_junc[u] = true;
            // Flood-mark immediately adjacent junction pixels as one topological junction.
            let mut stack = vec![u];
            while let Some(cur) = stack.pop() {
                for &nb in &adj[cur] {
                    if active[nb] && !visited_junc[nb] && active_deg(nb) >= 3 {
                        visited_junc[nb] = true;
                        stack.push(nb);
                    }
                }
            }
        }
    }

    // Trace active skeleton into ordered polyline chains.
    let raw_chains = trace_skeleton_chains(&node_coords, &adj, &active);

    let mut skeleton_paths: Vec<(Vec<Point>, bool)> = Vec::new();
    let mut primary_half_widths_mm: Vec<f64> = Vec::new();
    let mut total_skel_len_mm = 0.0;
    let mut best_chain_len = -1.0;

    for (chain_nodes, closed) in raw_chains {
        if chain_nodes.is_empty() {
            continue;
        }
        let raw_pts: Vec<Point> = chain_nodes
            .iter()
            .map(|&u| {
                let (x, y) = node_coords[u];
                mapping.to_mm(
                    region.min_x as f64 + x as f64 + 0.5,
                    region.min_y as f64 + y as f64 + 0.5,
                )
            })
            .collect();

        let len_mm: f64 = raw_pts.windows(2).map(|pair| pair[0].dist(pair[1])).sum();
        total_skel_len_mm += len_mm;

        let half_ws: Vec<f64> = chain_nodes
            .iter()
            .map(|&u| {
                let (x, y) = node_coords[u];
                let d = edt_sq[y * w + x].sqrt();
                ((d - 0.25).max(0.5)) * mapping.mm_per_px
            })
            .collect();

        let smoothed = if closed {
            raw_pts.clone()
        } else {
            let sm = smooth_open_polyline(&raw_pts, smoothing);
            douglas_peucker_open(&sm, (0.10 + 0.15 * smoothing).min(median_width_mm * 0.25))
        };

        if len_mm > best_chain_len {
            best_chain_len = len_mm;
            primary_half_widths_mm = half_ws;
        }
        skeleton_paths.push((smoothed, closed));
    }

    // Keep longest skeleton path first.
    skeleton_paths.sort_by(|a, b| {
        let la: f64 = a.0.windows(2).map(|w| w[0].dist(w[1])).sum();
        let lb: f64 = b.0.windows(2).map(|w| w[0].dist(w[1])).sum();
        lb.total_cmp(&la)
    });

    // Compute aspect ratio from both skeleton length and PCA pixel inertia tensor.
    let pca_aspect = compute_pca_aspect(region);
    let skel_aspect = (total_skel_len_mm + median_width_mm) / median_width_mm.max(0.15);
    let aspect_ratio = skel_aspect.max(pca_aspect);

    RegionShapeMetrics {
        median_width_mm,
        max_width_mm,
        aspect_ratio,
        branch_junctions,
        skeleton_paths,
        primary_half_widths_mm,
    }
}

fn prune_skeleton_spurs(
    coords: &[(usize, usize)],
    adj: &[Vec<usize>],
    edt_sq: &[f64],
    w: usize,
    active: &mut [bool],
) {
    let n = coords.len();
    for _pass in 0..4 {
        let mut endpoints = Vec::new();
        for u in 0..n {
            if !active[u] {
                continue;
            }
            let deg = adj[u].iter().filter(|&&v| active[v]).count();
            if deg == 1 {
                endpoints.push(u);
            }
        }
        if endpoints.is_empty() {
            break;
        }

        let mut removed_any = false;
        for ep in endpoints {
            if !active[ep] {
                continue;
            }
            let mut branch = vec![ep];
            let mut prev = usize::MAX;
            let mut cur = ep;
            let mut length = 0.0f64;

            let junction = loop {
                let nexts: Vec<usize> = adj[cur]
                    .iter()
                    .copied()
                    .filter(|&v| active[v] && v != prev)
                    .collect();
                if nexts.len() != 1 {
                    break if nexts.len() >= 2 { Some(cur) } else { None };
                }
                let nxt = nexts[0];
                let (x0, y0) = coords[cur];
                let (x1, y1) = coords[nxt];
                let dx = x1 as f64 - x0 as f64;
                let dy = y1 as f64 - y0 as f64;
                length += (dx * dx + dy * dy).sqrt();
                prev = cur;
                cur = nxt;

                let deg = adj[cur].iter().filter(|&&v| active[v]).count();
                if deg >= 3 {
                    break Some(cur);
                }
                if deg <= 1 {
                    break None;
                }
                branch.push(cur);
            };

            if let Some(junc) = junction {
                let (jx, jy) = coords[junc];
                let junc_r = edt_sq[jy * w + jx].sqrt();
                let spur_limit = (junc_r * 1.6).max(3.0);
                if length <= spur_limit {
                    for &node in &branch {
                        active[node] = false;
                    }
                    removed_any = true;
                }
            }
        }
        if !removed_any {
            break;
        }
    }
}

fn trace_skeleton_chains(
    coords: &[(usize, usize)],
    adj: &[Vec<usize>],
    active: &[bool],
) -> Vec<(Vec<usize>, bool)> {
    let n = coords.len();
    let mut visited_edges: HashSet<(usize, usize)> = HashSet::new();
    let mut chains: Vec<(Vec<usize>, bool)> = Vec::new();

    let edge_key = |a: usize, b: usize| if a < b { (a, b) } else { (b, a) };

    let active_neighbors =
        |u: usize| -> Vec<usize> { adj[u].iter().copied().filter(|&v| active[v]).collect() };

    // Start from all non-degree-2 vertices (endpoints & junctions).
    for (start, &is_active) in active.iter().enumerate().take(n) {
        if !is_active {
            continue;
        }
        let nbs = active_neighbors(start);
        if nbs.len() == 2 {
            continue;
        }
        if nbs.is_empty() {
            chains.push((vec![start], false));
            continue;
        }
        for first_nb in nbs {
            let ek = edge_key(start, first_nb);
            if visited_edges.contains(&ek) {
                continue;
            }
            visited_edges.insert(ek);
            let mut chain = vec![start, first_nb];
            let mut prev = start;
            let mut cur = first_nb;

            loop {
                let cur_nbs = active_neighbors(cur);
                if cur_nbs.len() != 2 {
                    break;
                }
                let next = if cur_nbs[0] == prev {
                    cur_nbs[1]
                } else {
                    cur_nbs[0]
                };
                let nek = edge_key(cur, next);
                if visited_edges.contains(&nek) {
                    break;
                }
                visited_edges.insert(nek);
                chain.push(next);
                prev = cur;
                cur = next;
                if cur == start {
                    break;
                }
            }

            let closed = chain.len() >= 3 && chain[0] == chain[chain.len() - 1];
            if closed {
                chain.pop();
            }
            chains.push((chain, closed));
        }
    }

    // Remaining unvisited edges belong to pure closed cycles (every node has degree 2).
    for (start, &is_active) in active.iter().enumerate().take(n) {
        if !is_active {
            continue;
        }
        for first_nb in active_neighbors(start) {
            let ek = edge_key(start, first_nb);
            if visited_edges.contains(&ek) {
                continue;
            }
            visited_edges.insert(ek);
            let mut chain = vec![start];
            let mut prev = start;
            let mut cur = first_nb;

            while cur != start {
                chain.push(cur);
                let next = active_neighbors(cur)
                    .into_iter()
                    .find(|&v| v != prev && !visited_edges.contains(&edge_key(cur, v)));
                let Some(nxt) = next else {
                    break;
                };
                visited_edges.insert(edge_key(cur, nxt));
                prev = cur;
                cur = nxt;
            }
            if chain.len() >= 3 {
                chains.push((chain, true));
            }
        }
    }

    // If a simple open curve had a small diagonal 3-pixel triangle cluster, merge into one
    // longest chain if possible; for clean unbranched shapes, `chains` already has length 1.
    let _ = coords;
    chains
}

fn compute_pca_aspect(region: &ConnectedRegion) -> f64 {
    if region.pixel_count < 4 {
        return 1.0;
    }
    let w = region.width;
    let h = region.height;
    let mut sx = 0.0;
    let mut sy = 0.0;
    for y in 0..h {
        for x in 0..w {
            if region.mask[y * w + x] {
                sx += x as f64;
                sy += y as f64;
            }
        }
    }
    let n = region.pixel_count as f64;
    let mx = sx / n;
    let my = sy / n;

    let mut cxx = 0.0;
    let mut cxy = 0.0;
    let mut cyy = 0.0;
    for y in 0..h {
        for x in 0..w {
            if region.mask[y * w + x] {
                let dx = x as f64 - mx;
                let dy = y as f64 - my;
                cxx += dx * dx;
                cxy += dx * dy;
                cyy += dy * dy;
            }
        }
    }
    cxx /= n;
    cxy /= n;
    cyy /= n;

    let trace = cxx + cyy;
    let disc = ((cxx - cyy) * (cxx - cyy) + 4.0 * cxy * cxy).sqrt();
    let lam1 = 0.5 * (trace + disc);
    let lam2 = (0.5 * (trace - disc)).max(0.083); // minimum variance of a 1px width = 1/12
    (lam1 / lam2).max(1.0).sqrt()
}

/// Construct paired left/right `SatinRail` curves and directional `SatinRung`s from an
/// elongated region's skeleton centerline and outer boundary polygon.
pub fn build_satin_rail(
    centerline: &[Point],
    outer_poly: &[Point],
    fallback_half_width_mm: f64,
    max_width_mm: f64,
    smoothing: f64,
) -> Option<SatinRail> {
    if centerline.len() < 2 || outer_poly.len() < 3 {
        return None;
    }

    // Extend endpoints slightly along end tangents up to the outer contour so the satin
    // stitches cover the full column tips cleanly.
    let mut ext = centerline.to_vec();
    let max_ext = (fallback_half_width_mm * 1.4).max(0.8);

    if let Some(first_t) = ray_polygon_hit(ext[0], ext[0].sub(ext[1]).normalize(), outer_poly)
        && first_t > 0.05
        && first_t <= max_ext
    {
        let dir = ext[0].sub(ext[1]).normalize();
        ext[0] = ext[0].add(dir.scale(first_t));
    }
    let last_idx = ext.len() - 1;
    if let Some(last_t) = ray_polygon_hit(
        ext[last_idx],
        ext[last_idx].sub(ext[last_idx - 1]).normalize(),
        outer_poly,
    ) && last_t > 0.05
        && last_t <= max_ext
    {
        let dir = ext[last_idx].sub(ext[last_idx - 1]).normalize();
        ext[last_idx] = ext[last_idx].add(dir.scale(last_t));
    }

    let total_len: f64 = ext.windows(2).map(|w| w[0].dist(w[1])).sum();
    if total_len < 1.2 {
        return None;
    }

    // Resample centerline into uniform stations every ~1.2 mm.
    let n_stations = ((total_len / 1.2).ceil() as usize).clamp(5, 80);
    let stations = resample_polyline(&ext, n_stations);
    let max_ray = (max_width_mm * 0.72).max(fallback_half_width_mm * 1.6);
    let min_half = (fallback_half_width_mm * 0.35).max(0.35);

    let mut left_pts = Vec::with_capacity(stations.len());
    let mut right_pts = Vec::with_capacity(stations.len());

    for i in 0..stations.len() {
        let tangent = if i == 0 {
            stations[1].sub(stations[0]).normalize()
        } else if i + 1 == stations.len() {
            stations[i].sub(stations[i - 1]).normalize()
        } else {
            let t1 = stations[i].sub(stations[i - 1]).normalize();
            let t2 = stations[i + 1].sub(stations[i]).normalize();
            let avg = t1.add(t2);
            if avg.len_sq() < 1e-6 {
                t1
            } else {
                avg.normalize()
            }
        };
        let n = tangent.perp();
        let c = stations[i];

        // Cast rays to both sides of the boundary polygon.
        let hit_l = ray_polygon_hit(c, n, outer_poly)
            .filter(|&d| d >= min_half && d <= max_ray)
            .unwrap_or(fallback_half_width_mm);
        let hit_r = ray_polygon_hit(c, n.scale(-1.0), outer_poly)
            .filter(|&d| d >= min_half && d <= max_ray)
            .unwrap_or(fallback_half_width_mm);

        left_pts.push(c.add(n.scale(hit_l)));
        right_pts.push(c.sub(n.scale(hit_r)));
    }

    let left_sm = smooth_open_polyline(&left_pts, (smoothing * 0.65).clamp(0.2, 0.7));
    let right_sm = smooth_open_polyline(&right_pts, (smoothing * 0.65).clamp(0.2, 0.7));

    // Validate rails: positive separation, bounded width, no adjacent rung crossings.
    let mut avg_sep = 0.0;
    for i in 0..left_sm.len() {
        let sep = left_sm[i].dist(right_sm[i]);
        if !sep.is_finite() || sep < 0.4 || sep > max_width_mm * 1.35 {
            return None;
        }
        avg_sep += sep;
        if i > 0 {
            let v_prev = right_sm[i - 1].sub(left_sm[i - 1]);
            let v_curr = right_sm[i].sub(left_sm[i]);
            if v_prev.dot(v_curr) <= 0.0 {
                return None;
            }
        }
    }
    avg_sep /= left_sm.len() as f64;
    if avg_sep < 0.6 {
        return None;
    }

    // Emit evenly spaced stitch-direction rungs (~every 4 mm along the column).
    let rung_step = (left_sm.len() / ((total_len / 4.0).round() as usize).clamp(2, 16)).max(1);
    let mut rungs = Vec::new();
    let mut i = 0;
    while i < left_sm.len() {
        rungs.push(SatinRung {
            left: left_sm[i],
            right: right_sm[i],
        });
        i += rung_step;
    }
    if let (Some(&l_last), Some(&r_last)) = (left_sm.last(), right_sm.last())
        && rungs
            .last()
            .is_none_or(|r| r.left.dist(l_last) > 0.5 || r.right.dist(r_last) > 0.5)
    {
        rungs.push(SatinRung {
            left: l_last,
            right: r_last,
        });
    }

    let fit_tol = (0.12 + 0.15 * smoothing).max(0.08);
    let left_path = fit_bezier_path(&left_sm, false, fit_tol);
    let right_path = fit_bezier_path(&right_sm, false, fit_tol);

    if left_path.approx_length() < 0.8 || right_path.approx_length() < 0.8 {
        return None;
    }

    Some(SatinRail {
        left: left_path,
        right: right_path,
        rungs,
    })
}

/// Nearest positive distance `t > 0` where ray `origin + t * dir` hits any edge of `poly`.
pub fn ray_polygon_hit(origin: Point, dir: Point, poly: &[Point]) -> Option<f64> {
    let n = poly.len();
    if n < 3 {
        return None;
    }
    let mut best_t = f64::INFINITY;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let e = b.sub(a);
        let denom = dir.cross(e);
        if denom.abs() <= 1e-12 {
            continue;
        }
        let ao = a.sub(origin);
        let t = ao.cross(e) / denom;
        let u = ao.cross(dir) / denom;
        if t > 1e-4 && (-1e-5..=1.0 + 1e-5).contains(&u) && t < best_t {
            best_t = t;
        }
    }
    best_t.is_finite().then_some(best_t)
}

fn resample_polyline(pts: &[Point], count: usize) -> Vec<Point> {
    if pts.len() < 2 || count < 2 {
        return pts.to_vec();
    }
    let mut cum = vec![0.0f64; pts.len()];
    for i in 1..pts.len() {
        cum[i] = cum[i - 1] + pts[i].dist(pts[i - 1]);
    }
    let total = cum[pts.len() - 1];
    if total <= 1e-9 {
        return vec![pts[0], pts[pts.len() - 1]];
    }

    let mut out = Vec::with_capacity(count);
    let mut seg = 0usize;
    for k in 0..count {
        let target = total * (k as f64) / ((count - 1) as f64);
        while seg + 1 < pts.len() - 1 && cum[seg + 1] < target {
            seg += 1;
        }
        let seg_len = (cum[seg + 1] - cum[seg]).max(1e-12);
        let t = ((target - cum[seg]) / seg_len).clamp(0.0, 1.0);
        out.push(pts[seg].lerp(pts[seg + 1], t));
    }
    out
}

/// Apply fabric preset parameters cleanly to a `StitchParams` block.
pub fn params_for_fill(fabric: FabricType, angle_deg: f64, area_mm2: f64) -> StitchParams {
    let preset = fabric.preset();
    let mut params = StitchParams::fill_default(angle_deg);
    params.pull_comp_mm = preset.recommended_pull_comp_mm;
    params.density_mm = preset.recommended_density_mm;

    let mut underlay = vec![UnderlayKind::EdgeRun];
    if !underlay.contains(&preset.recommended_underlay)
        && preset.recommended_underlay != UnderlayKind::None
    {
        underlay.push(preset.recommended_underlay);
    }
    if area_mm2 >= 180.0 && !underlay.contains(&UnderlayKind::Tatami) {
        underlay.push(UnderlayKind::Tatami);
    }
    params.underlay = underlay;
    params
}

/// Apply fabric preset parameters cleanly to a Satin column `StitchParams`.
pub fn params_for_satin(fabric: FabricType, width_mm: f64) -> StitchParams {
    let preset = fabric.preset();
    let mut params = StitchParams::satin_default();
    params.pull_comp_mm = preset.recommended_pull_comp_mm;
    params.density_mm = preset.recommended_density_mm;

    let mut underlay = vec![UnderlayKind::CenterRun];
    if width_mm >= 2.4
        && preset.recommended_underlay != UnderlayKind::None
        && !underlay.contains(&preset.recommended_underlay)
    {
        underlay.push(preset.recommended_underlay);
    }
    params.underlay = underlay;
    params
}

/// Apply fabric preset parameters cleanly to a running/bean/outline `StitchParams`.
pub fn params_for_run(fabric: FabricType, style: RunStyle) -> StitchParams {
    let preset = fabric.preset();
    let mut params = StitchParams::run_default();
    params.density_mm = preset.recommended_density_mm;
    if style == RunStyle::SatinBorder {
        params.pull_comp_mm = preset.recommended_pull_comp_mm;
        params.underlay = vec![UnderlayKind::CenterRun];
    }
    params
}

/// Internal intermediate candidate before final layer sequencing and ID assignment.
#[derive(Debug, Clone)]
struct ClassifiedItem {
    color_idx: usize,
    thread: ThreadColor,
    area_mm2: f64,
    bounds: BBox,
    tier: u8,
    kind_label: &'static str,
    geometry: ObjectGeometry,
    params: StitchParams,
}

/// Classify all traced regions into `Fill`, `Satin`, or `Run`, apply fabric presets,
/// optionally emit outline passes, and sequence back-to-front grouping matching spools.
pub fn classify_and_sequence(
    traced_regions: Vec<TracedRegion>,
    threads: &[ThreadColor],
    mapping: PixelToMm,
    options: &AutoDigitizeOptions,
) -> (Vec<ThreadColor>, Vec<StitchObject>) {
    if traced_regions.is_empty() {
        return (Vec::new(), Vec::new());
    }

    let total_area_mm2: f64 = traced_regions
        .iter()
        .map(|r| r.area_mm2)
        .sum::<f64>()
        .max(1.0);
    let mut items: Vec<ClassifiedItem> = Vec::with_capacity(traced_regions.len());
    let mut outline_sources: Vec<(BezierPath, f64, BBox)> = Vec::new();

    // Track how many regions per color have been assigned so angles stay varied across colors
    // and adjacent regions.
    let mut color_region_counter: HashMap<usize, usize> = HashMap::new();

    for traced in traced_regions {
        let color_idx = traced.region.color_idx;
        let thread = threads
            .get(color_idx)
            .cloned()
            .unwrap_or_else(|| ThreadColor::from_rgb("t_auto", "Auto Thread", 40, 40, 40));

        let metrics = analyze_region_shape(&traced.region, mapping, options.smoothing);
        let bounds = traced.outer_path.bounds();

        let has_holes = !traced.hole_paths.is_empty();
        let is_thin_run = !has_holes
            && metrics.median_width_mm < RUN_MAX_MEDIAN_WIDTH_MM
            && !metrics.skeleton_paths.is_empty();
        let is_satin_column = !has_holes
            && metrics.branch_junctions == 0
            && metrics.median_width_mm >= RUN_MAX_MEDIAN_WIDTH_MM
            && metrics.max_width_mm <= options.satin_max_width_mm
            && metrics.aspect_ratio >= SATIN_MIN_ASPECT_RATIO
            && !metrics.skeleton_paths.is_empty();

        if is_thin_run {
            // Build combined skeleton path (supports multi-stroke or single open/closed line).
            let mut run_path = BezierPath::new(false);
            let fit_tol = (0.10 + 0.14 * options.smoothing).max(0.06);
            for (skel_pts, closed) in &metrics.skeleton_paths {
                if skel_pts.len() < 2 {
                    continue;
                }
                let fitted = fit_bezier_path(skel_pts, *closed, fit_tol);
                run_path.segments.extend(fitted.segments);
            }
            if !run_path.segments.is_empty() && run_path.approx_length() >= 0.8 {
                let run_w = metrics.median_width_mm.clamp(0.6, 1.5);
                items.push(ClassifiedItem {
                    color_idx,
                    thread,
                    area_mm2: traced.area_mm2,
                    bounds,
                    tier: 3,
                    kind_label: "Bean Run",
                    geometry: ObjectGeometry::Run {
                        path: run_path,
                        style: RunStyle::TripleBean,
                        width_mm: run_w,
                    },
                    params: params_for_run(options.fabric, RunStyle::TripleBean),
                });
                continue;
            }
        }

        if is_satin_column {
            let (centerline, closed) = &metrics.skeleton_paths[0];
            if !closed
                && let Some(rail) = build_satin_rail(
                    centerline,
                    &traced.outer_poly,
                    metrics.median_width_mm * 0.5,
                    options.satin_max_width_mm,
                    options.smoothing,
                )
            {
                if options.include_outline && traced.area_mm2 >= 24.0 {
                    outline_sources.push((traced.outer_path.clone(), traced.area_mm2, bounds));
                }
                items.push(ClassifiedItem {
                    color_idx,
                    thread,
                    area_mm2: traced.area_mm2,
                    bounds,
                    tier: 2,
                    kind_label: "Satin",
                    geometry: ObjectGeometry::Satin { rail },
                    params: params_for_satin(options.fabric, metrics.median_width_mm),
                });
                continue;
            }
        }

        // Broad shape, branched shape, or shape with interior holes -> Tatami Fill with
        // automatically varied stitch angle per color/region.
        let sub_idx = color_region_counter.entry(color_idx).or_insert(0);
        let angle_idx = (color_idx + *sub_idx * 2) % FILL_ANGLE_PALETTE.len();
        *sub_idx += 1;
        let angle_deg = FILL_ANGLE_PALETTE[angle_idx];

        let area_frac = traced.area_mm2 / total_area_mm2;
        let tier = if area_frac >= 0.14 {
            0
        } else if area_frac >= 0.025 {
            1
        } else {
            2
        };

        if options.include_outline && traced.area_mm2 >= 12.0 {
            outline_sources.push((traced.outer_path.clone(), traced.area_mm2, bounds));
        }

        items.push(ClassifiedItem {
            color_idx,
            thread,
            area_mm2: traced.area_mm2,
            bounds,
            tier,
            kind_label: "Fill",
            geometry: ObjectGeometry::Fill {
                outer: traced.outer_path,
                holes: traced.hole_paths,
                pattern: FillPattern::TatamiStandard,
            },
            params: params_for_fill(options.fabric, angle_deg, traced.area_mm2),
        });
    }

    // Optional outline pass on top of fills (Tier 4).
    if options.include_outline && !outline_sources.is_empty() {
        let outline_thread = outline_thread_for_brand(options.brand);
        let outline_color_idx = threads.len();
        for (path, area_mm2, bounds) in outline_sources {
            let (style, width_mm) = if area_mm2 >= 65.0 {
                (RunStyle::SatinBorder, 1.8)
            } else {
                (RunStyle::TripleBean, 1.0)
            };
            items.push(ClassifiedItem {
                color_idx: outline_color_idx,
                thread: outline_thread.clone(),
                area_mm2,
                bounds,
                tier: 4,
                kind_label: "Outline",
                geometry: ObjectGeometry::Run {
                    path,
                    style,
                    width_mm,
                },
                params: params_for_run(options.fabric, style),
            });
        }
    }

    // Back-to-front ordering:
    // 1. Largest background fills first (tier 0) -> medium fills (tier 1) -> small fills &
    //    satins (tier 2) -> fine bean runs (tier 3) -> outlines (tier 4).
    // 2. Within each tier, group by thread color (descending total color area) so adjacent
    //    layers of the same thread minimize color stops.
    // 3. Bridge across tier boundaries: if the next tier contains a color group matching the
    //    previous tier's last emitted color, stitch that color group first to save a stop!
    let ordered = sequence_items_back_to_front(items);

    let mut used_palette: Vec<ThreadColor> = Vec::new();
    let mut objects: Vec<StitchObject> = Vec::with_capacity(ordered.len());
    let mut name_counters: HashMap<(String, &'static str), usize> = HashMap::new();

    for (i, item) in ordered.into_iter().enumerate() {
        let thread_id = if let Some(existing) = used_palette.iter().find(|t| t.id == item.thread.id)
        {
            existing.id.clone()
        } else {
            let id = item.thread.id.clone();
            used_palette.push(item.thread.clone());
            id
        };

        let count = name_counters
            .entry((item.thread.name.clone(), item.kind_label))
            .or_insert(0);
        *count += 1;

        objects.push(StitchObject {
            id: format!("ad_{i}"),
            name: format!("{} {} {}", item.thread.name, item.kind_label, *count),
            thread_id,
            visible: true,
            locked: false,
            group: None,
            geometry: item.geometry,
            params: item.params,
        });
    }

    // Ensure every emitted BezierPath has valid segments (defensive guard).
    objects.retain(|obj| match &obj.geometry {
        ObjectGeometry::Fill { outer, .. } => outer
            .segments
            .iter()
            .any(|s| !matches!(s, PathSegment::MoveTo { .. } | PathSegment::Close)),
        ObjectGeometry::Run { path, .. } => path.segments.len() >= 2,
        ObjectGeometry::Satin { rail } => {
            rail.left.segments.len() >= 2 && rail.right.segments.len() >= 2
        }
        _ => true,
    });

    (used_palette, objects)
}

fn sequence_items_back_to_front(items: Vec<ClassifiedItem>) -> Vec<ClassifiedItem> {
    let mut by_tier: [Vec<ClassifiedItem>; 5] =
        [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for item in items {
        let t = usize::from(item.tier.min(4));
        by_tier[t].push(item);
    }

    let mut result = Vec::new();
    let mut last_thread_id: Option<String> = None;

    for tier_items in by_tier {
        if tier_items.is_empty() {
            continue;
        }
        // Group items in this tier by thread_id.
        let mut groups: HashMap<String, Vec<ClassifiedItem>> = HashMap::new();
        for item in tier_items {
            groups.entry(item.thread.id.clone()).or_default().push(item);
        }

        // Order color groups: matching previous tier's last color first (saves a stop),
        // then descending total area (deterministic tie-break by color_idx and thread id).
        let mut group_list: Vec<(String, f64, usize, Vec<ClassifiedItem>)> = groups
            .into_iter()
            .map(|(tid, mut vec)| {
                let area: f64 = vec.iter().map(|x| x.area_mm2).sum();
                let cidx = vec[0].color_idx;
                // Within a color group, sort largest first then nearest-neighbor travel order.
                vec.sort_by(|a, b| b.area_mm2.total_cmp(&a.area_mm2));
                let ordered_vec = nearest_neighbor_order(vec);
                (tid, area, cidx, ordered_vec)
            })
            .collect();

        group_list.sort_by(|a, b| {
            let a_matches = last_thread_id.as_deref() == Some(a.0.as_str());
            let b_matches = last_thread_id.as_deref() == Some(b.0.as_str());
            b_matches
                .cmp(&a_matches)
                .then_with(|| b.1.total_cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.0.cmp(&b.0))
        });

        for (tid, _, _, vec) in group_list {
            last_thread_id = Some(tid);
            result.extend(vec);
        }
    }

    result
}

fn nearest_neighbor_order(mut items: Vec<ClassifiedItem>) -> Vec<ClassifiedItem> {
    if items.len() <= 2 {
        return items;
    }
    let mut out = Vec::with_capacity(items.len());
    let first = items.remove(0);
    let mut cur_center = first.bounds.center();
    out.push(first);

    while !items.is_empty() {
        let mut best_i = 0usize;
        let mut best_d2 = f64::INFINITY;
        for (i, item) in items.iter().enumerate() {
            let d2 = cur_center.dist_sq(item.bounds.center());
            if d2 < best_d2 {
                best_d2 = d2;
                best_i = i;
            }
        }
        let next = items.remove(best_i);
        cur_center = next.bounds.center();
        out.push(next);
    }

    out
}
