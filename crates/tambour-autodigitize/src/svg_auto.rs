//! Vector SVG auto-digitizer: parses `<path>`, `<rect>`, `<circle>`, `<ellipse>`,
//! `<polygon>`, `<polyline>`, `<line>` with fills, strokes, `viewBox`, `<g>` style
//! inheritance, and 2D affine transforms into embroidery stitch objects.

use std::collections::HashMap;
use tambour_model::{
    AutoDigitizeOptions, BBox, BezierPath, FillPattern, HoopSpec, ObjectGeometry, PathSegment,
    Point, RunStyle, StitchObject, TambourDocument, TambourError, TambourResult, ThreadColor,
};

use crate::classify::{
    FILL_ANGLE_PALETTE, build_satin_rail, params_for_fill, params_for_run, params_for_satin,
};
use crate::color::{Lab, outline_thread_for_brand, snap_clusters_to_threads};
use crate::trace::{ensure_ccw, ensure_cw, nest_polygons_with_holes, signed_area};

/// 2D affine transformation matrix `[a, b, c, d, e, f]` matching the SVG spec:
/// `x' = a*x + c*y + e`, `y' = b*x + d*y + f`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Transform2D {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self::identity()
    }
}

impl Transform2D {
    const fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }

    fn multiply(self, rhs: Self) -> Self {
        Self {
            a: self.a * rhs.a + self.c * rhs.b,
            b: self.b * rhs.a + self.d * rhs.b,
            c: self.a * rhs.c + self.c * rhs.d,
            d: self.b * rhs.c + self.d * rhs.d,
            e: self.a * rhs.e + self.c * rhs.f + self.e,
            f: self.b * rhs.e + self.d * rhs.f + self.f,
        }
    }

    #[inline]
    fn apply(self, p: Point) -> Point {
        Point::new(
            self.a * p.x + self.c * p.y + self.e,
            self.b * p.x + self.d * p.y + self.f,
        )
    }

    /// Mean isotropic scale factor (for transforming stroke widths).
    fn mean_scale(self) -> f64 {
        let det = (self.a * self.d - self.b * self.c).abs();
        if det > 1e-12 { det.sqrt() } else { 1.0 }
    }
}

#[derive(Debug, Clone)]
struct StyleState {
    fill: Option<[u8; 3]>,
    fill_none: bool,
    fill_opacity: f64,
    stroke: Option<[u8; 3]>,
    stroke_width: f64,
    stroke_opacity: f64,
    opacity: f64,
    visible: bool,
    transform: Transform2D,
}

impl Default for StyleState {
    fn default() -> Self {
        Self {
            fill: Some([0, 0, 0]),
            fill_none: false,
            fill_opacity: 1.0,
            stroke: None,
            stroke_width: 1.0,
            stroke_opacity: 1.0,
            opacity: 1.0,
            visible: true,
            transform: Transform2D::identity(),
        }
    }
}

#[derive(Debug, Clone)]
struct ParsedSvgShape {
    tag: String,
    subpaths: Vec<BezierPath>,
    fill: Option<[u8; 3]>,
    stroke: Option<[u8; 3]>,
    stroke_width: f64,
}

#[derive(Debug, Clone, Copy)]
struct ViewBox {
    min_x: f64,
    min_y: f64,
    width: f64,
    height: f64,
}

/// Auto-digitize an SVG document string into a `TambourDocument`.
pub fn digitize_svg(svg: &str, options: &AutoDigitizeOptions) -> TambourResult<TambourDocument> {
    if !options.target_width_mm.is_finite() || options.target_width_mm <= 0.0 {
        return Err(TambourError::InvalidInput(
            "target_width_mm must be positive and finite".into(),
        ));
    }
    let trimmed = svg.trim();
    if trimmed.is_empty() {
        return Err(TambourError::InvalidInput("SVG input is empty".into()));
    }

    let (view_box, mut shapes) = parse_svg_document(trimmed)?;
    if shapes.is_empty() {
        return Err(TambourError::Format {
            format: "svg".into(),
            message: "SVG contains no visible vector shapes".into(),
        });
    }

    // Determine source coordinate span (viewBox if present, otherwise geometry bounds).
    let raw_bounds = compute_shapes_bounds(&shapes);
    let canvas_area = view_box
        .map(|vb| vb.width * vb.height)
        .unwrap_or_else(|| raw_bounds.width() * raw_bounds.height());

    // When `remove_background == true`, drop a leading full-canvas background rectangle
    // covering >= 92% of the canvas area with no stroke (if other foreground shapes exist).
    if options.remove_background && shapes.len() > 1 && canvas_area > 1e-3 {
        let first_is_bg = {
            let first = &shapes[0];
            if first.tag == "rect" && first.fill.is_some() && first.stroke.is_none() {
                let b = compute_subpaths_bounds(&first.subpaths);
                let frac = (b.width() * b.height()) / canvas_area;
                frac >= 0.92
            } else {
                false
            }
        };
        if first_is_bg {
            shapes.remove(0);
        }
    }

    // Compute foreground bounds for crisp centering & scaling within `target_width_mm`.
    let fg_bounds = compute_shapes_bounds(&shapes);
    let ref_bounds = if !fg_bounds.is_empty() && fg_bounds.width().max(fg_bounds.height()) > 1e-6 {
        fg_bounds
    } else if let Some(vb) = view_box {
        BBox::new(
            vb.min_x,
            vb.min_y,
            vb.min_x + vb.width,
            vb.min_y + vb.height,
        )
    } else {
        return Err(TambourError::Format {
            format: "svg".into(),
            message: "SVG geometry has degenerate zero bounds".into(),
        });
    };

    let span = ref_bounds.width().max(ref_bounds.height()).max(1e-6);
    let mm_per_unit = options.target_width_mm / span;
    let center = ref_bounds.center();

    // Transform all subpaths from SVG Y-down space into centered Tambour Y-up mm space.
    for shape in &mut shapes {
        for path in &mut shape.subpaths {
            map_path_svg_to_mm(path, center, mm_per_unit);
        }
        shape.stroke_width *= mm_per_unit;
    }

    // Collect weighted RGB palette across all fills & strokes and snap to brand threads.
    let mut color_weights: HashMap<[u8; 3], usize> = HashMap::new();
    for shape in &shapes {
        let b = compute_subpaths_bounds(&shape.subpaths);
        let area_w = (b.width() * b.height()).round().max(1.0) as usize;
        let perim_w = (2.0 * (b.width() + b.height())).round().max(1.0) as usize;
        if let Some(rgb) = shape.fill {
            *color_weights.entry(rgb).or_insert(0) += area_w;
        }
        if let Some(rgb) = shape.stroke {
            *color_weights.entry(rgb).or_insert(0) += perim_w;
        }
    }

    let mut unique_colors: Vec<([u8; 3], usize)> = color_weights.into_iter().collect();
    unique_colors.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let max_colors = options.max_colors.clamp(2, 16);
    let (rgb_to_thread_idx, snapped_threads) =
        snap_svg_colors(&unique_colors, max_colors, options.brand);

    let mut doc = TambourDocument::new("svg_autodigitized", "Auto-Digitized SVG");
    doc.fabric = options.fabric;
    doc.palette.clear();

    let mut objects: Vec<StitchObject> = Vec::new();
    let mut fill_angle_idx = 0usize;
    let mut pending_outlines: Vec<(BezierPath, f64)> = Vec::new();
    let mut obj_counter = 0usize;

    for shape in shapes {
        // 1. Filled geometry -> Satin (if narrow elongated bar without holes) or Tatami Fill.
        if let Some(fill_rgb) = shape.fill {
            let t_idx = rgb_to_thread_idx.get(&fill_rgb).copied().unwrap_or(0);
            let thread = snapped_threads.get(t_idx).cloned().unwrap_or_else(|| {
                ThreadColor::from_rgb("t_svg", "SVG Thread", fill_rgb[0], fill_rgb[1], fill_rgb[2])
            });
            let thread_id = doc.ensure_thread(thread.clone());

            let filled_subpaths = extract_filled_regions(&shape.subpaths);
            for (outer_path, outer_poly, hole_paths, area_mm2) in filled_subpaths {
                if area_mm2 < options.min_region_area_mm2.min(0.4) {
                    continue;
                }
                if options.include_outline && shape.stroke.is_none() && area_mm2 >= 12.0 {
                    pending_outlines.push((outer_path.clone(), area_mm2));
                }

                // Check if narrow elongated filled bar without holes -> Satin column!
                if hole_paths.is_empty()
                    && let Some((rail, width_mm)) =
                        try_build_svg_satin(&outer_poly, area_mm2, options)
                {
                    let id = format!("svg_{obj_counter}");
                    obj_counter += 1;
                    objects.push(StitchObject {
                        id,
                        name: format!("{} Satin {}", thread.name, obj_counter),
                        thread_id: thread_id.clone(),
                        visible: true,
                        locked: false,
                        group: None,
                        geometry: ObjectGeometry::Satin { rail },
                        params: params_for_satin(options.fabric, width_mm),
                    });
                    continue;
                }

                let angle_deg = FILL_ANGLE_PALETTE[fill_angle_idx % FILL_ANGLE_PALETTE.len()];
                fill_angle_idx += 1;
                let id = format!("svg_{obj_counter}");
                obj_counter += 1;
                objects.push(StitchObject {
                    id,
                    name: format!("{} Fill {}", thread.name, obj_counter),
                    thread_id: thread_id.clone(),
                    visible: true,
                    locked: false,
                    group: None,
                    geometry: ObjectGeometry::Fill {
                        outer: outer_path,
                        holes: hole_paths,
                        pattern: FillPattern::TatamiStandard,
                    },
                    params: params_for_fill(options.fabric, angle_deg, area_mm2),
                });
            }
        }

        // 2. Stroked geometry -> TripleBean (thin < 1.2 mm) or SatinBorder (>= 1.2 mm).
        if let Some(stroke_rgb) = shape.stroke
            && shape.stroke_width > 0.01
        {
            let t_idx = rgb_to_thread_idx.get(&stroke_rgb).copied().unwrap_or(0);
            let thread = snapped_threads.get(t_idx).cloned().unwrap_or_else(|| {
                ThreadColor::from_rgb(
                    "t_svg_stroke",
                    "SVG Stroke",
                    stroke_rgb[0],
                    stroke_rgb[1],
                    stroke_rgb[2],
                )
            });
            let thread_id = doc.ensure_thread(thread.clone());

            let (style, width_mm, label) = if shape.stroke_width < 1.2 {
                (
                    RunStyle::TripleBean,
                    shape.stroke_width.clamp(0.5, 1.2),
                    "Bean Run",
                )
            } else {
                (
                    RunStyle::SatinBorder,
                    shape.stroke_width.min(options.satin_max_width_mm.max(1.5)),
                    "Satin Border",
                )
            };

            for sub in shape.subpaths {
                if sub.approx_length() < 0.4 {
                    continue;
                }
                let id = format!("svg_{obj_counter}");
                obj_counter += 1;
                objects.push(StitchObject {
                    id,
                    name: format!("{} {} {}", thread.name, label, obj_counter),
                    thread_id: thread_id.clone(),
                    visible: true,
                    locked: false,
                    group: None,
                    geometry: ObjectGeometry::Run {
                        path: sub,
                        style,
                        width_mm,
                    },
                    params: params_for_run(options.fabric, style),
                });
            }
        }
    }

    // Optional outline pass on filled SVG shapes.
    if options.include_outline && !pending_outlines.is_empty() {
        let outline_thread = outline_thread_for_brand(options.brand);
        let thread_id = doc.ensure_thread(outline_thread.clone());
        for (path, area_mm2) in pending_outlines {
            let (style, width_mm) = if area_mm2 >= 65.0 {
                (RunStyle::SatinBorder, 1.8)
            } else {
                (RunStyle::TripleBean, 1.0)
            };
            let id = format!("svg_{obj_counter}");
            obj_counter += 1;
            objects.push(StitchObject {
                id,
                name: format!("{} Outline {}", outline_thread.name, obj_counter),
                thread_id: thread_id.clone(),
                visible: true,
                locked: false,
                group: None,
                geometry: ObjectGeometry::Run {
                    path,
                    style,
                    width_mm,
                },
                params: params_for_run(options.fabric, style),
            });
        }
    }

    if objects.is_empty() {
        return Err(TambourError::Format {
            format: "svg".into(),
            message: "No stitchable geometry produced from SVG".into(),
        });
    }

    if doc.palette.is_empty() {
        doc.palette = ThreadColor::default_palette();
    }

    let mut total_bounds = BBox::empty();
    for obj in &objects {
        total_bounds = total_bounds.union(obj.geometry.approx_bounds());
    }
    doc.hoop = select_hoop_for_bounds(total_bounds);
    doc.objects = objects;

    Ok(doc)
}

pub(crate) fn select_hoop_for_bounds(bounds: BBox) -> HoopSpec {
    let w = bounds.width();
    let h = bounds.height();
    if w <= 98.0 && h <= 98.0 {
        HoopSpec::hoop_100x100()
    } else if w <= 128.0 && h <= 178.0 {
        HoopSpec::hoop_130x180()
    } else if w <= 198.0 && h <= 198.0 {
        HoopSpec::hoop_200x200()
    } else {
        HoopSpec::hoop_360x260()
    }
}

fn snap_svg_colors(
    unique_colors: &[([u8; 3], usize)],
    max_colors: usize,
    brand: tambour_model::ThreadBrand,
) -> (HashMap<[u8; 3], usize>, Vec<ThreadColor>) {
    if unique_colors.is_empty() {
        return (HashMap::new(), Vec::new());
    }

    // Build initial Lab centroids; merge closest pairs if color count exceeds `max_colors`.
    let mut clusters: Vec<(Lab, usize, Vec<[u8; 3]>)> = unique_colors
        .iter()
        .map(|&(rgb, w)| (Lab::from_srgb(rgb[0], rgb[1], rgb[2]), w, vec![rgb]))
        .collect();

    while clusters.len() > max_colors {
        let mut best_pair = (0usize, 1usize);
        let mut best_de = f64::INFINITY;
        for i in 0..clusters.len() {
            for j in (i + 1)..clusters.len() {
                let de = clusters[i].0.delta_e2000(clusters[j].0);
                if de < best_de {
                    best_de = de;
                    best_pair = (i, j);
                }
            }
        }
        let (i, j) = best_pair;
        let wi = clusters[i].1 as f64;
        let wj = clusters[j].1 as f64;
        let wt = wi + wj;
        clusters[i].0 = Lab::new(
            (clusters[i].0.l * wi + clusters[j].0.l * wj) / wt,
            (clusters[i].0.a * wi + clusters[j].0.a * wj) / wt,
            (clusters[i].0.b * wi + clusters[j].0.b * wj) / wt,
        );
        clusters[i].1 += clusters[j].1;
        let moved = clusters.remove(j);
        clusters[i].2.extend(moved.2);
    }

    let centroids: Vec<Lab> = clusters.iter().map(|c| c.0).collect();
    let weights: Vec<usize> = clusters.iter().map(|c| c.1).collect();
    let snapped = snap_clusters_to_threads(brand, &centroids, &weights);

    let mut map = HashMap::new();
    for (ci, (_, _, rgbs)) in clusters.into_iter().enumerate() {
        let t_idx = snapped.cluster_to_thread[ci];
        for rgb in rgbs {
            map.insert(rgb, t_idx);
        }
    }

    (map, snapped.threads)
}

/// Pair closed SVG subpaths into `(outer_path, outer_poly, hole_paths, area_mm2)`.
fn extract_filled_regions(
    subpaths: &[BezierPath],
) -> Vec<(BezierPath, Vec<Point>, Vec<BezierPath>, f64)> {
    // Flatten each subpath into a polygon to determine nesting and orientation.
    let mut indexed_polys: Vec<(usize, Vec<Point>)> = Vec::new();
    for (idx, sp) in subpaths.iter().enumerate() {
        let flattened = sp.flatten(0.18);
        if let Some(mut poly) = flattened.into_iter().next() {
            if poly.len() >= 2 && poly.first() == poly.last() {
                poly.pop();
            }
            if poly.len() >= 3 && signed_area(&poly).abs() > 1e-4 {
                indexed_polys.push((idx, poly));
            }
        }
    }
    if indexed_polys.is_empty() {
        return Vec::new();
    }

    // Fast path for a single simple closed shape: preserve exact original BezierPath curves!
    if indexed_polys.len() == 1 {
        let (idx, poly) = indexed_polys.remove(0);
        let area = signed_area(&poly);
        let mut path = subpaths[idx].clone();
        path.closed = true;
        if !matches!(path.segments.last(), Some(PathSegment::Close)) {
            path.segments.push(PathSegment::Close);
        }
        if area < 0.0 {
            path = reverse_bezier_path(&path);
        }
        let ccw_poly = ensure_ccw(poly);
        return vec![(path, ccw_poly, Vec::new(), area.abs())];
    }

    // Compound path with multiple subpaths (e.g., outer + holes): nest via containment depth.
    let raw_loops: Vec<Vec<Point>> = indexed_polys.iter().map(|(_, p)| p.clone()).collect();
    let nested = nest_polygons_with_holes(raw_loops);

    let mut out = Vec::with_capacity(nested.len());
    for (outer_poly, hole_polys) in nested {
        let outer_area = signed_area(&outer_poly).abs();
        let holes_area: f64 = hole_polys.iter().map(|h| signed_area(h).abs()).sum();
        let area = (outer_area - holes_area).max(0.0);

        let outer_path = match_subpath_for_poly(&outer_poly, &indexed_polys, subpaths, true);
        let hole_paths = hole_polys
            .iter()
            .map(|hp| match_subpath_for_poly(hp, &indexed_polys, subpaths, false))
            .collect();
        out.push((outer_path, outer_poly, hole_paths, area));
    }

    out
}

fn match_subpath_for_poly(
    target_poly: &[Point],
    indexed_polys: &[(usize, Vec<Point>)],
    subpaths: &[BezierPath],
    want_ccw: bool,
) -> BezierPath {
    let target_area = signed_area(target_poly).abs();
    let target_bounds = BBox::from_points(target_poly);
    let target_center = target_bounds.center();

    let best = indexed_polys.iter().min_by(|(_, pa), (_, pb)| {
        let ca = BBox::from_points(pa).center();
        let cb = BBox::from_points(pb).center();
        let sa = ca.dist(target_center) + (signed_area(pa).abs() - target_area).abs();
        let sb = cb.dist(target_center) + (signed_area(pb).abs() - target_area).abs();
        sa.total_cmp(&sb)
    });

    if let Some(&(idx, ref orig_poly)) = best {
        let mut path = subpaths[idx].clone();
        path.closed = true;
        if !matches!(path.segments.last(), Some(PathSegment::Close)) {
            path.segments.push(PathSegment::Close);
        }
        let orig_is_ccw = signed_area(orig_poly) > 0.0;
        if orig_is_ccw != want_ccw {
            path = reverse_bezier_path(&path);
        }
        path
    } else {
        let poly = if want_ccw {
            ensure_ccw(target_poly.to_vec())
        } else {
            ensure_cw(target_poly.to_vec())
        };
        BezierPath::from_polyline(&poly, true)
    }
}

/// Reverse the segment traversal direction of a `BezierPath` (preserves exact curves).
fn reverse_bezier_path(path: &BezierPath) -> BezierPath {
    enum Seg {
        Line(Point, Point),
        Quad(Point, Point, Point),
        Cubic(Point, Point, Point, Point),
    }

    let mut segs = Vec::new();
    let mut start = Point::new(0.0, 0.0);
    let mut cur = Point::new(0.0, 0.0);

    for &s in &path.segments {
        match s {
            PathSegment::MoveTo { to } => {
                start = to;
                cur = to;
            }
            PathSegment::LineTo { to } => {
                if cur.dist(to) > 1e-6 {
                    segs.push(Seg::Line(cur, to));
                }
                cur = to;
            }
            PathSegment::QuadTo { ctrl, to } => {
                segs.push(Seg::Quad(cur, ctrl, to));
                cur = to;
            }
            PathSegment::CubicTo { ctrl1, ctrl2, to } => {
                segs.push(Seg::Cubic(cur, ctrl1, ctrl2, to));
                cur = to;
            }
            PathSegment::Close => {
                if cur.dist(start) > 1e-6 {
                    segs.push(Seg::Line(cur, start));
                }
                cur = start;
            }
        }
    }

    if segs.is_empty() {
        return path.clone();
    }

    let mut out = BezierPath::new(path.closed);
    let end_pt = match segs.last() {
        Some(Seg::Line(_, b)) | Some(Seg::Quad(_, _, b)) | Some(Seg::Cubic(_, _, _, b)) => *b,
        None => start,
    };
    out.segments.push(PathSegment::MoveTo { to: end_pt });
    for seg in segs.into_iter().rev() {
        match seg {
            Seg::Line(a, _) => out.segments.push(PathSegment::LineTo { to: a }),
            Seg::Quad(a, c, _) => out.segments.push(PathSegment::QuadTo { ctrl: c, to: a }),
            Seg::Cubic(a, c1, c2, _) => out.segments.push(PathSegment::CubicTo {
                ctrl1: c2,
                ctrl2: c1,
                to: a,
            }),
        }
    }
    if path.closed {
        out.segments.push(PathSegment::Close);
    }
    out
}

/// Detect narrow elongated filled SVG shapes (bars/ribbons) and synthesize a `SatinRail`.
fn try_build_svg_satin(
    poly: &[Point],
    area_mm2: f64,
    options: &AutoDigitizeOptions,
) -> Option<(tambour_model::SatinRail, f64)> {
    if poly.len() < 3 || area_mm2 < 1.5 {
        return None;
    }

    // Compute PCA major axis of boundary vertices.
    let n = poly.len() as f64;
    let mut mx = 0.0;
    let mut my = 0.0;
    for &p in poly {
        mx += p.x;
        my += p.y;
    }
    mx /= n;
    my /= n;

    let mut cxx = 0.0;
    let mut cxy = 0.0;
    let mut cyy = 0.0;
    for &p in poly {
        let dx = p.x - mx;
        let dy = p.y - my;
        cxx += dx * dx;
        cxy += dx * dy;
        cyy += dy * dy;
    }

    let angle = 0.5 * (2.0 * cxy).atan2(cxx - cyy);
    let major = Point::new(angle.cos(), angle.sin());
    let minor = major.perp();

    let mut min_u = f64::INFINITY;
    let mut max_u = f64::NEG_INFINITY;
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for &p in poly {
        let rel = Point::new(p.x - mx, p.y - my);
        let u = rel.dot(major);
        let v = rel.dot(minor);
        min_u = min_u.min(u);
        max_u = max_u.max(u);
        min_v = min_v.min(v);
        max_v = max_v.max(v);
    }

    let length_mm = (max_u - min_u).max(0.0);
    let width_mm = (max_v - min_v).max(0.0);
    if width_mm < 1.1 || width_mm > options.satin_max_width_mm || length_mm < width_mm * 2.2 {
        return None;
    }

    // Require compact bar occupancy so L-shapes / hollow silhouettes don't misclassify.
    let fill_ratio = area_mm2 / (length_mm * width_mm).max(1e-6);
    if fill_ratio < 0.65 {
        return None;
    }

    let mid_v = 0.5 * (min_v + max_v);
    let inset = (width_mm * 0.25).min(length_mm * 0.15);
    let p_start = Point::new(mx, my)
        .add(major.scale(min_u + inset))
        .add(minor.scale(mid_v));
    let p_end = Point::new(mx, my)
        .add(major.scale(max_u - inset))
        .add(minor.scale(mid_v));
    let centerline = vec![p_start, p_start.lerp(p_end, 0.5), p_end];

    let rail = build_satin_rail(
        &centerline,
        poly,
        width_mm * 0.5,
        options.satin_max_width_mm,
        options.smoothing,
    )?;
    Some((rail, width_mm))
}

fn map_path_svg_to_mm(path: &mut BezierPath, center: Point, scale: f64) {
    let map_pt = |p: Point| Point::new((p.x - center.x) * scale, (center.y - p.y) * scale);
    for seg in &mut path.segments {
        match seg {
            PathSegment::MoveTo { to } | PathSegment::LineTo { to } => *to = map_pt(*to),
            PathSegment::QuadTo { ctrl, to } => {
                *ctrl = map_pt(*ctrl);
                *to = map_pt(*to);
            }
            PathSegment::CubicTo { ctrl1, ctrl2, to } => {
                *ctrl1 = map_pt(*ctrl1);
                *ctrl2 = map_pt(*ctrl2);
                *to = map_pt(*to);
            }
            PathSegment::Close => {}
        }
    }
}

fn transform_bezier_path(path: &mut BezierPath, xf: Transform2D) {
    for seg in &mut path.segments {
        match seg {
            PathSegment::MoveTo { to } | PathSegment::LineTo { to } => *to = xf.apply(*to),
            PathSegment::QuadTo { ctrl, to } => {
                *ctrl = xf.apply(*ctrl);
                *to = xf.apply(*to);
            }
            PathSegment::CubicTo { ctrl1, ctrl2, to } => {
                *ctrl1 = xf.apply(*ctrl1);
                *ctrl2 = xf.apply(*ctrl2);
                *to = xf.apply(*to);
            }
            PathSegment::Close => {}
        }
    }
}

fn compute_subpaths_bounds(subpaths: &[BezierPath]) -> BBox {
    let mut b = BBox::empty();
    for sp in subpaths {
        b = b.union(sp.bounds());
    }
    b
}

fn compute_shapes_bounds(shapes: &[ParsedSvgShape]) -> BBox {
    let mut b = BBox::empty();
    for s in shapes {
        b = b.union(compute_subpaths_bounds(&s.subpaths));
    }
    b
}

/// Lightweight, resilient SVG XML scanner supporting `<svg>`, `<g>`, style inheritance,
/// transforms, and all basic shapes + full `<path d="...">` grammar.
fn parse_svg_document(svg: &str) -> TambourResult<(Option<ViewBox>, Vec<ParsedSvgShape>)> {
    let bytes = svg.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;
    let mut found_svg = false;
    let mut view_box: Option<ViewBox> = None;
    let mut style_stack: Vec<StyleState> = vec![StyleState::default()];
    let mut shapes: Vec<ParsedSvgShape> = Vec::new();
    let mut ignored_depth = 0usize;

    while pos < len {
        // Seek next '<'
        let Some(lt_rel) = svg[pos..].find('<') else {
            break;
        };
        pos += lt_rel;

        if svg[pos..].starts_with("<!--") {
            if let Some(end) = svg[pos + 4..].find("-->") {
                pos += 4 + end + 3;
                continue;
            } else {
                break;
            }
        }
        if svg[pos..].starts_with("<![CDATA[") {
            if let Some(end) = svg[pos + 9..].find("]]>") {
                pos += 9 + end + 3;
                continue;
            } else {
                break;
            }
        }
        if svg[pos..].starts_with("<?") {
            if let Some(end) = svg[pos + 2..].find("?>") {
                pos += 2 + end + 2;
                continue;
            } else {
                break;
            }
        }
        if svg[pos..].starts_with("<!") {
            if let Some(end) = svg[pos + 2..].find('>') {
                pos += 2 + end + 1;
                continue;
            } else {
                break;
            }
        }

        // Find matching '>' outside quotes.
        let Some(tag_end) = find_tag_end(svg, pos + 1) else {
            break;
        };
        let tag_body = svg[pos + 1..tag_end].trim();
        pos = tag_end + 1;

        if tag_body.is_empty() {
            continue;
        }

        // Closing tag `</name>`
        if let Some(rest) = tag_body.strip_prefix('/') {
            let tag_name = rest
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            let local_name = strip_xml_ns(&tag_name);
            if is_ignored_container(local_name) {
                ignored_depth = ignored_depth.saturating_sub(1);
            } else if ignored_depth == 0
                && matches!(local_name, "g" | "svg" | "a" | "switch")
                && style_stack.len() > 1
            {
                style_stack.pop();
            }
            continue;
        }

        let self_closing = tag_body.ends_with('/');
        let inner = if self_closing {
            tag_body[..tag_body.len() - 1].trim()
        } else {
            tag_body
        };

        let (raw_tag, attr_str) = split_tag_name(inner);
        let tag_lower = raw_tag.to_ascii_lowercase();
        let local_tag = strip_xml_ns(&tag_lower);

        if is_ignored_container(local_tag) {
            if !self_closing {
                ignored_depth += 1;
            }
            continue;
        }
        if ignored_depth > 0 {
            continue;
        }

        let attrs = parse_xml_attributes(attr_str);

        if local_tag == "svg" {
            found_svg = true;
            if view_box.is_none() {
                view_box = parse_view_box(&attrs);
            }
        }

        let parent_style = style_stack.last().cloned().unwrap_or_default();
        let cur_style = apply_style_attributes(&parent_style, &attrs);

        if matches!(local_tag, "g" | "svg" | "a" | "switch") && !self_closing {
            style_stack.push(cur_style);
            continue;
        }

        if !cur_style.visible {
            continue;
        }

        let mut subpaths = match local_tag {
            "path" => attrs
                .get("d")
                .map(|d| parse_svg_path_data(d))
                .unwrap_or_default(),
            "rect" => parse_rect(&attrs).into_iter().collect(),
            "circle" => parse_circle(&attrs).into_iter().collect(),
            "ellipse" => parse_ellipse(&attrs).into_iter().collect(),
            "polygon" => parse_poly(&attrs, true).into_iter().collect(),
            "polyline" => parse_poly(&attrs, false).into_iter().collect(),
            "line" => parse_line(&attrs).into_iter().collect(),
            _ => Vec::new(),
        };

        if subpaths.is_empty() {
            continue;
        }

        for sp in &mut subpaths {
            transform_bezier_path(sp, cur_style.transform);
        }

        let eff_fill = if cur_style.fill_none || cur_style.opacity * cur_style.fill_opacity < 0.05 {
            None
        } else if local_tag == "line" || local_tag == "polyline" {
            // Lines and open polylines do not carry a default black fill unless explicitly set.
            if attrs.contains_key("fill") || has_style_prop(&attrs, "fill") {
                cur_style.fill
            } else {
                None
            }
        } else {
            cur_style.fill
        };

        let eff_stroke = if cur_style.opacity * cur_style.stroke_opacity < 0.05 {
            None
        } else {
            cur_style.stroke
        };

        if eff_fill.is_none() && eff_stroke.is_none() {
            continue;
        }

        shapes.push(ParsedSvgShape {
            tag: local_tag.to_string(),
            subpaths,
            fill: eff_fill,
            stroke: eff_stroke,
            stroke_width: (cur_style.stroke_width * cur_style.transform.mean_scale()).max(0.0),
        });
    }

    if !found_svg {
        return Err(TambourError::Format {
            format: "svg".into(),
            message: "Input does not contain an <svg> root element".into(),
        });
    }

    Ok((view_box, shapes))
}

fn is_ignored_container(tag: &str) -> bool {
    matches!(
        tag,
        "defs"
            | "style"
            | "clippath"
            | "mask"
            | "pattern"
            | "lineargradient"
            | "radialgradient"
            | "filter"
            | "title"
            | "desc"
            | "metadata"
            | "script"
            | "symbol"
    )
}

fn strip_xml_ns(tag: &str) -> &str {
    tag.rsplit(':').next().unwrap_or(tag)
}

fn find_tag_end(s: &str, start: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) => {
                if b == q {
                    quote = None;
                }
            }
            None => match b {
                b'"' | b'\'' => quote = Some(b),
                b'>' => return Some(i),
                _ => {}
            },
        }
        i += 1;
    }
    None
}

fn split_tag_name(inner: &str) -> (&str, &str) {
    for (i, ch) in inner.char_indices() {
        if ch.is_whitespace() {
            return (&inner[..i], inner[i..].trim());
        }
    }
    (inner, "")
}

fn parse_xml_attributes(s: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let bytes = s.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;

    while i < n {
        while i < n && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= n {
            break;
        }
        let name_start = i;
        while i < n && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let name = s[name_start..i].to_ascii_lowercase();
        while i < n && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= n || bytes[i] != b'=' {
            continue;
        }
        i += 1; // skip '='
        while i < n && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= n {
            break;
        }
        let val = if bytes[i] == b'"' || bytes[i] == b'\'' {
            let q = bytes[i];
            i += 1;
            let v_start = i;
            while i < n && bytes[i] != q {
                i += 1;
            }
            let v = s[v_start..i].to_string();
            if i < n {
                i += 1;
            }
            v
        } else {
            let v_start = i;
            while i < n && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            s[v_start..i].to_string()
        };
        if !name.is_empty() {
            map.insert(name, val);
        }
    }

    map
}

fn has_style_prop(attrs: &HashMap<String, String>, prop: &str) -> bool {
    let Some(style) = attrs.get("style") else {
        return false;
    };
    style.split(';').any(|decl| {
        decl.split_once(':')
            .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(prop))
    })
}

fn apply_style_attributes(parent: &StyleState, attrs: &HashMap<String, String>) -> StyleState {
    let mut state = parent.clone();

    // First apply presentation attributes, then inline CSS `style="..."` overrides.
    let mut apply_prop = |k: &str, v: &str| {
        let val = v.trim();
        match k {
            "fill" => {
                if val.eq_ignore_ascii_case("none") || val.eq_ignore_ascii_case("transparent") {
                    state.fill = None;
                    state.fill_none = true;
                } else if let Some(rgb) = parse_svg_color(val) {
                    state.fill = Some(rgb);
                    state.fill_none = false;
                }
            }
            "stroke" => {
                if val.eq_ignore_ascii_case("none") || val.eq_ignore_ascii_case("transparent") {
                    state.stroke = None;
                } else if let Some(rgb) = parse_svg_color(val) {
                    state.stroke = Some(rgb);
                }
            }
            "stroke-width" => {
                if let Some(w) = parse_svg_length(val) {
                    state.stroke_width = w.max(0.0);
                }
            }
            "opacity" => {
                if let Ok(o) = val.parse::<f64>() {
                    state.opacity = (state.opacity * o.clamp(0.0, 1.0)).clamp(0.0, 1.0);
                }
            }
            "fill-opacity" => {
                if let Ok(o) = val.parse::<f64>() {
                    state.fill_opacity = o.clamp(0.0, 1.0);
                }
            }
            "stroke-opacity" => {
                if let Ok(o) = val.parse::<f64>() {
                    state.stroke_opacity = o.clamp(0.0, 1.0);
                }
            }
            "display" => {
                if val.eq_ignore_ascii_case("none") {
                    state.visible = false;
                }
            }
            "visibility" => {
                if val.eq_ignore_ascii_case("hidden") || val.eq_ignore_ascii_case("collapse") {
                    state.visible = false;
                } else if val.eq_ignore_ascii_case("visible") {
                    state.visible = true;
                }
            }
            _ => {}
        }
    };

    for key in [
        "fill",
        "stroke",
        "stroke-width",
        "opacity",
        "fill-opacity",
        "stroke-opacity",
        "display",
        "visibility",
    ] {
        if let Some(v) = attrs.get(key) {
            apply_prop(key, v);
        }
    }

    if let Some(style) = attrs.get("style") {
        for decl in style.split(';') {
            if let Some((k, v)) = decl.split_once(':') {
                apply_prop(&k.trim().to_ascii_lowercase(), v);
            }
        }
    }

    if let Some(tf_str) = attrs.get("transform") {
        let local_tf = parse_transform_list(tf_str);
        state.transform = state.transform.multiply(local_tf);
    }

    state
}

fn parse_view_box(attrs: &HashMap<String, String>) -> Option<ViewBox> {
    if let Some(vb) = attrs.get("viewbox") {
        let nums = parse_number_list(vb);
        if nums.len() >= 4 && nums[2] > 0.0 && nums[3] > 0.0 {
            return Some(ViewBox {
                min_x: nums[0],
                min_y: nums[1],
                width: nums[2],
                height: nums[3],
            });
        }
    }
    let w = attrs.get("width").and_then(|s| parse_svg_length(s))?;
    let h = attrs.get("height").and_then(|s| parse_svg_length(s))?;
    if w > 0.0 && h > 0.0 {
        Some(ViewBox {
            min_x: 0.0,
            min_y: 0.0,
            width: w,
            height: h,
        })
    } else {
        None
    }
}

fn parse_svg_length(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || t.ends_with('%') {
        return None;
    }
    let (num_str, factor) = if let Some(x) = t.strip_suffix("px") {
        (x, 1.0)
    } else if let Some(x) = t.strip_suffix("mm") {
        (x, 3.779_527_559)
    } else if let Some(x) = t.strip_suffix("cm") {
        (x, 37.795_275_59)
    } else if let Some(x) = t.strip_suffix("in") {
        (x, 96.0)
    } else if let Some(x) = t.strip_suffix("pt") {
        (x, 96.0 / 72.0)
    } else if let Some(x) = t.strip_suffix("pc") {
        (x, 16.0)
    } else {
        (t, 1.0)
    };
    let v = num_str.trim().parse::<f64>().ok()?;
    v.is_finite().then_some(v * factor)
}

fn parse_transform_list(s: &str) -> Transform2D {
    let mut total = Transform2D::identity();
    let mut rest = s.trim();

    while !rest.is_empty() {
        let Some(open) = rest.find('(') else {
            break;
        };
        let Some(close_rel) = rest[open + 1..].find(')') else {
            break;
        };
        let func = rest[..open].trim().trim_start_matches(',').trim();
        let args = parse_number_list(&rest[open + 1..open + 1 + close_rel]);
        rest = rest[open + 1 + close_rel + 1..].trim();

        let tf = match func.to_ascii_lowercase().as_str() {
            "matrix" if args.len() >= 6 => Transform2D {
                a: args[0],
                b: args[1],
                c: args[2],
                d: args[3],
                e: args[4],
                f: args[5],
            },
            "translate" if !args.is_empty() => {
                let tx = args[0];
                let ty = args.get(1).copied().unwrap_or(0.0);
                Transform2D {
                    a: 1.0,
                    b: 0.0,
                    c: 0.0,
                    d: 1.0,
                    e: tx,
                    f: ty,
                }
            }
            "scale" if !args.is_empty() => {
                let sx = args[0];
                let sy = args.get(1).copied().unwrap_or(sx);
                Transform2D {
                    a: sx,
                    b: 0.0,
                    c: 0.0,
                    d: sy,
                    e: 0.0,
                    f: 0.0,
                }
            }
            "rotate" if !args.is_empty() => {
                let rad = args[0].to_radians();
                let (sin_a, cos_a) = rad.sin_cos();
                let rot = Transform2D {
                    a: cos_a,
                    b: sin_a,
                    c: -sin_a,
                    d: cos_a,
                    e: 0.0,
                    f: 0.0,
                };
                if args.len() >= 3 {
                    let cx = args[1];
                    let cy = args[2];
                    let t1 = Transform2D {
                        e: cx,
                        f: cy,
                        ..Transform2D::identity()
                    };
                    let t2 = Transform2D {
                        e: -cx,
                        f: -cy,
                        ..Transform2D::identity()
                    };
                    t1.multiply(rot).multiply(t2)
                } else {
                    rot
                }
            }
            "skewx" if !args.is_empty() => Transform2D {
                c: args[0].to_radians().tan(),
                ..Transform2D::identity()
            },
            "skewy" if !args.is_empty() => Transform2D {
                b: args[0].to_radians().tan(),
                ..Transform2D::identity()
            },
            _ => Transform2D::identity(),
        };
        total = total.multiply(tf);
    }

    total
}

fn parse_rect(attrs: &HashMap<String, String>) -> Option<BezierPath> {
    let x = attrs
        .get("x")
        .and_then(|s| parse_svg_length(s))
        .unwrap_or(0.0);
    let y = attrs
        .get("y")
        .and_then(|s| parse_svg_length(s))
        .unwrap_or(0.0);
    let w = attrs.get("width").and_then(|s| parse_svg_length(s))?;
    let h = attrs.get("height").and_then(|s| parse_svg_length(s))?;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }

    let rx_opt = attrs.get("rx").and_then(|s| parse_svg_length(s));
    let ry_opt = attrs.get("ry").and_then(|s| parse_svg_length(s));
    let (rx, ry) = match (rx_opt, ry_opt) {
        (Some(a), Some(b)) => (a.clamp(0.0, w * 0.5), b.clamp(0.0, h * 0.5)),
        (Some(a), None) => (a.clamp(0.0, w * 0.5), a.clamp(0.0, h * 0.5)),
        (None, Some(b)) => (b.clamp(0.0, w * 0.5), b.clamp(0.0, h * 0.5)),
        (None, None) => (0.0, 0.0),
    };

    if rx <= 1e-6 || ry <= 1e-6 {
        return Some(BezierPath::from_polyline(
            &[
                Point::new(x, y),
                Point::new(x + w, y),
                Point::new(x + w, y + h),
                Point::new(x, y + h),
            ],
            true,
        ));
    }

    const K: f64 = 0.552_284_749_831;
    let kx = rx * K;
    let ky = ry * K;
    let x1 = x + w;
    let y1 = y + h;

    Some(BezierPath {
        segments: vec![
            PathSegment::MoveTo {
                to: Point::new(x + rx, y),
            },
            PathSegment::LineTo {
                to: Point::new(x1 - rx, y),
            },
            PathSegment::CubicTo {
                ctrl1: Point::new(x1 - rx + kx, y),
                ctrl2: Point::new(x1, y + ry - ky),
                to: Point::new(x1, y + ry),
            },
            PathSegment::LineTo {
                to: Point::new(x1, y1 - ry),
            },
            PathSegment::CubicTo {
                ctrl1: Point::new(x1, y1 - ry + ky),
                ctrl2: Point::new(x1 - rx + kx, y1),
                to: Point::new(x1 - rx, y1),
            },
            PathSegment::LineTo {
                to: Point::new(x + rx, y1),
            },
            PathSegment::CubicTo {
                ctrl1: Point::new(x + rx - kx, y1),
                ctrl2: Point::new(x, y1 - ry + ky),
                to: Point::new(x, y1 - ry),
            },
            PathSegment::LineTo {
                to: Point::new(x, y + ry),
            },
            PathSegment::CubicTo {
                ctrl1: Point::new(x, y + ry - ky),
                ctrl2: Point::new(x + rx - kx, y),
                to: Point::new(x + rx, y),
            },
            PathSegment::Close,
        ],
        closed: true,
    })
}

fn parse_circle(attrs: &HashMap<String, String>) -> Option<BezierPath> {
    let cx = attrs
        .get("cx")
        .and_then(|s| parse_svg_length(s))
        .unwrap_or(0.0);
    let cy = attrs
        .get("cy")
        .and_then(|s| parse_svg_length(s))
        .unwrap_or(0.0);
    let r = attrs.get("r").and_then(|s| parse_svg_length(s))?;
    if r <= 0.0 {
        return None;
    }
    Some(BezierPath::circle(Point::new(cx, cy), r))
}

fn parse_ellipse(attrs: &HashMap<String, String>) -> Option<BezierPath> {
    let cx = attrs
        .get("cx")
        .and_then(|s| parse_svg_length(s))
        .unwrap_or(0.0);
    let cy = attrs
        .get("cy")
        .and_then(|s| parse_svg_length(s))
        .unwrap_or(0.0);
    let rx = attrs.get("rx").and_then(|s| parse_svg_length(s))?;
    let ry = attrs.get("ry").and_then(|s| parse_svg_length(s))?;
    if rx <= 0.0 || ry <= 0.0 {
        return None;
    }
    Some(BezierPath::ellipse(Point::new(cx, cy), rx, ry))
}

fn parse_poly(attrs: &HashMap<String, String>, closed: bool) -> Option<BezierPath> {
    let nums = parse_number_list(attrs.get("points")?);
    if nums.len() < 4 {
        return None;
    }
    let pts: Vec<Point> = nums
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[x, y]| Point::new(x, y))
        .collect();
    if closed && pts.len() < 3 {
        return None;
    }
    Some(BezierPath::from_polyline(&pts, closed))
}

fn parse_line(attrs: &HashMap<String, String>) -> Option<BezierPath> {
    let x1 = attrs
        .get("x1")
        .and_then(|s| parse_svg_length(s))
        .unwrap_or(0.0);
    let y1 = attrs
        .get("y1")
        .and_then(|s| parse_svg_length(s))
        .unwrap_or(0.0);
    let x2 = attrs
        .get("x2")
        .and_then(|s| parse_svg_length(s))
        .unwrap_or(0.0);
    let y2 = attrs
        .get("y2")
        .and_then(|s| parse_svg_length(s))
        .unwrap_or(0.0);
    let p1 = Point::new(x1, y1);
    let p2 = Point::new(x2, y2);
    if p1.dist(p2) <= 1e-6 {
        return None;
    }
    Some(BezierPath::from_polyline(&[p1, p2], false))
}

/// Parse an SVG `<path d="...">` string into one `BezierPath` per subpath.
fn parse_svg_path_data(d: &str) -> Vec<BezierPath> {
    let mut reader = PathDataReader::new(d);
    let mut subpaths: Vec<BezierPath> = Vec::new();
    let mut current: Option<BezierPath> = None;

    let mut cur = Point::new(0.0, 0.0);
    let mut start = Point::new(0.0, 0.0);
    let mut last_cubic_ctrl: Option<Point> = None;
    let mut last_quad_ctrl: Option<Point> = None;
    let mut cmd: Option<u8> = None;

    while let Some(next_byte) = reader.peek_non_sep() {
        if next_byte.is_ascii_alphabetic() {
            cmd = reader.take_byte();
        } else if cmd.is_none() {
            break;
        }
        let Some(c) = cmd else {
            break;
        };

        match c {
            b'M' | b'm' => {
                let Some(x) = reader.next_number() else {
                    break;
                };
                let Some(y) = reader.next_number() else {
                    break;
                };
                if let Some(prev) = current.take()
                    && prev.segments.len() >= 2
                {
                    subpaths.push(prev);
                }
                let pt = if c == b'm' {
                    Point::new(cur.x + x, cur.y + y)
                } else {
                    Point::new(x, y)
                };
                let mut sp = BezierPath::new(false);
                sp.segments.push(PathSegment::MoveTo { to: pt });
                current = Some(sp);
                cur = pt;
                start = pt;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
                // Per SVG spec, subsequent coordinate pairs after M/m are implicit L/l.
                cmd = Some(if c == b'm' { b'l' } else { b'L' });
            }
            b'L' | b'l' => {
                let Some(x) = reader.next_number() else {
                    break;
                };
                let Some(y) = reader.next_number() else {
                    break;
                };
                let to = if c == b'l' {
                    Point::new(cur.x + x, cur.y + y)
                } else {
                    Point::new(x, y)
                };
                let sp = current.get_or_insert_with(|| {
                    let mut p = BezierPath::new(false);
                    p.segments.push(PathSegment::MoveTo { to: cur });
                    p
                });
                sp.segments.push(PathSegment::LineTo { to });
                cur = to;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'H' | b'h' => {
                let Some(x) = reader.next_number() else {
                    break;
                };
                let to = if c == b'h' {
                    Point::new(cur.x + x, cur.y)
                } else {
                    Point::new(x, cur.y)
                };
                if let Some(sp) = current.as_mut() {
                    sp.segments.push(PathSegment::LineTo { to });
                }
                cur = to;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'V' | b'v' => {
                let Some(y) = reader.next_number() else {
                    break;
                };
                let to = if c == b'v' {
                    Point::new(cur.x, cur.y + y)
                } else {
                    Point::new(cur.x, y)
                };
                if let Some(sp) = current.as_mut() {
                    sp.segments.push(PathSegment::LineTo { to });
                }
                cur = to;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'C' | b'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    reader.next_number(),
                    reader.next_number(),
                    reader.next_number(),
                    reader.next_number(),
                    reader.next_number(),
                    reader.next_number(),
                ) else {
                    break;
                };
                let (c1, c2, to) = if c == b'c' {
                    (
                        Point::new(cur.x + x1, cur.y + y1),
                        Point::new(cur.x + x2, cur.y + y2),
                        Point::new(cur.x + x, cur.y + y),
                    )
                } else {
                    (Point::new(x1, y1), Point::new(x2, y2), Point::new(x, y))
                };
                if let Some(sp) = current.as_mut() {
                    sp.segments.push(PathSegment::CubicTo {
                        ctrl1: c1,
                        ctrl2: c2,
                        to,
                    });
                }
                cur = to;
                last_cubic_ctrl = Some(c2);
                last_quad_ctrl = None;
            }
            b'S' | b's' => {
                let (Some(x2), Some(y2), Some(x), Some(y)) = (
                    reader.next_number(),
                    reader.next_number(),
                    reader.next_number(),
                    reader.next_number(),
                ) else {
                    break;
                };
                let c1 = match last_cubic_ctrl {
                    Some(prev_c2) => Point::new(2.0 * cur.x - prev_c2.x, 2.0 * cur.y - prev_c2.y),
                    None => cur,
                };
                let (c2, to) = if c == b's' {
                    (
                        Point::new(cur.x + x2, cur.y + y2),
                        Point::new(cur.x + x, cur.y + y),
                    )
                } else {
                    (Point::new(x2, y2), Point::new(x, y))
                };
                if let Some(sp) = current.as_mut() {
                    sp.segments.push(PathSegment::CubicTo {
                        ctrl1: c1,
                        ctrl2: c2,
                        to,
                    });
                }
                cur = to;
                last_cubic_ctrl = Some(c2);
                last_quad_ctrl = None;
            }
            b'Q' | b'q' => {
                let (Some(x1), Some(y1), Some(x), Some(y)) = (
                    reader.next_number(),
                    reader.next_number(),
                    reader.next_number(),
                    reader.next_number(),
                ) else {
                    break;
                };
                let (ctrl, to) = if c == b'q' {
                    (
                        Point::new(cur.x + x1, cur.y + y1),
                        Point::new(cur.x + x, cur.y + y),
                    )
                } else {
                    (Point::new(x1, y1), Point::new(x, y))
                };
                if let Some(sp) = current.as_mut() {
                    sp.segments.push(PathSegment::QuadTo { ctrl, to });
                }
                cur = to;
                last_quad_ctrl = Some(ctrl);
                last_cubic_ctrl = None;
            }
            b'T' | b't' => {
                let (Some(x), Some(y)) = (reader.next_number(), reader.next_number()) else {
                    break;
                };
                let ctrl = match last_quad_ctrl {
                    Some(prev_q) => Point::new(2.0 * cur.x - prev_q.x, 2.0 * cur.y - prev_q.y),
                    None => cur,
                };
                let to = if c == b't' {
                    Point::new(cur.x + x, cur.y + y)
                } else {
                    Point::new(x, y)
                };
                if let Some(sp) = current.as_mut() {
                    sp.segments.push(PathSegment::QuadTo { ctrl, to });
                }
                cur = to;
                last_quad_ctrl = Some(ctrl);
                last_cubic_ctrl = None;
            }
            b'A' | b'a' => {
                let (Some(rx), Some(ry), Some(x_rot), Some(large), Some(sweep), Some(x), Some(y)) = (
                    reader.next_number(),
                    reader.next_number(),
                    reader.next_number(),
                    reader.next_flag(),
                    reader.next_flag(),
                    reader.next_number(),
                    reader.next_number(),
                ) else {
                    break;
                };
                let to = if c == b'a' {
                    Point::new(cur.x + x, cur.y + y)
                } else {
                    Point::new(x, y)
                };
                if let Some(sp) = current.as_mut() {
                    emit_svg_arc_as_cubics(cur, to, rx, ry, x_rot, large, sweep, sp);
                }
                cur = to;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'Z' | b'z' => {
                if let Some(mut sp) = current.take() {
                    sp.closed = true;
                    sp.segments.push(PathSegment::Close);
                    if sp.segments.len() >= 2 {
                        subpaths.push(sp);
                    }
                }
                cur = start;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
                cmd = None;
            }
            _ => {
                cmd = None;
            }
        }
    }

    if let Some(sp) = current
        && sp.segments.len() >= 2
    {
        subpaths.push(sp);
    }

    subpaths
}

/// Convert an SVG elliptical arc command into exact cubic Bézier segments (W3C SVG 1.1 F.6.5).
#[allow(clippy::too_many_arguments)]
fn emit_svg_arc_as_cubics(
    p1: Point,
    p2: Point,
    rx_in: f64,
    ry_in: f64,
    x_axis_rot_deg: f64,
    large_arc: bool,
    sweep: bool,
    out: &mut BezierPath,
) {
    if p1.dist(p2) <= 1e-7 {
        return;
    }
    let mut rx = rx_in.abs();
    let mut ry = ry_in.abs();
    if rx <= 1e-7 || ry <= 1e-7 {
        out.segments.push(PathSegment::LineTo { to: p2 });
        return;
    }

    let phi = x_axis_rot_deg.to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();

    let dx2 = 0.5 * (p1.x - p2.x);
    let dy2 = 0.5 * (p1.y - p2.y);
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;

    let mut rx2 = rx * rx;
    let mut ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;

    let lambda = x1p2 / rx2 + y1p2 / ry2;
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
        rx2 = rx * rx;
        ry2 = ry * ry;
    }

    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-12);
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let coef = sign * (num / den).sqrt();
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);

    let cx = cos_phi * cxp - sin_phi * cyp + 0.5 * (p1.x + p2.x);
    let cy = sin_phi * cxp + cos_phi * cyp + 0.5 * (p1.y + p2.y);

    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;

    let theta1 = vec_angle(1.0, 0.0, ux, uy);
    let mut dtheta = vec_angle(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f64::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f64::consts::TAU;
    }

    let segs = ((dtheta.abs() / std::f64::consts::FRAC_PI_2).ceil() as usize).max(1);
    let step = dtheta / segs as f64;
    let alpha = (4.0 / 3.0) * (step * 0.25).tan();

    let map_arc = |a: f64| -> (Point, Point) {
        let (sa, ca) = a.sin_cos();
        let ex = rx * ca;
        let ey = ry * sa;
        let tx = -rx * sa;
        let ty = ry * ca;
        let pt = Point::new(
            cos_phi * ex - sin_phi * ey + cx,
            sin_phi * ex + cos_phi * ey + cy,
        );
        let deriv = Point::new(cos_phi * tx - sin_phi * ty, sin_phi * tx + cos_phi * ty);
        (pt, deriv)
    };

    for i in 0..segs {
        let a1 = theta1 + i as f64 * step;
        let a2 = theta1 + (i + 1) as f64 * step;
        let (q1, d1) = map_arc(a1);
        let (q2, d2) = map_arc(a2);
        let ctrl1 = q1.add(d1.scale(alpha));
        let ctrl2 = q2.sub(d2.scale(alpha));
        let to = if i + 1 == segs { p2 } else { q2 };
        out.segments.push(PathSegment::CubicTo { ctrl1, ctrl2, to });
    }
}

fn vec_angle(ux: f64, uy: f64, vx: f64, vy: f64) -> f64 {
    let dot = ux * vx + uy * vy;
    let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy))
        .sqrt()
        .max(1e-12);
    let ang = (dot / len).clamp(-1.0, 1.0).acos();
    if ux * vy - uy * vx < 0.0 { -ang } else { ang }
}

struct PathDataReader<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> PathDataReader<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_sep(&mut self) {
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_whitespace() || b == b',' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek_non_sep(&mut self) -> Option<u8> {
        self.skip_sep();
        self.bytes.get(self.pos).copied()
    }

    fn take_byte(&mut self) -> Option<u8> {
        let b = self.bytes.get(self.pos).copied()?;
        self.pos += 1;
        Some(b)
    }

    /// Read a single SVG arc flag (`'0'` or `'1'`), even when glued directly to the next token.
    fn next_flag(&mut self) -> Option<bool> {
        self.skip_sep();
        let b = self.bytes.get(self.pos).copied()?;
        match b {
            b'0' => {
                self.pos += 1;
                Some(false)
            }
            b'1' => {
                self.pos += 1;
                Some(true)
            }
            _ => None,
        }
    }

    /// Read one SVG floating-point number, handling glued signs (`10-20`) and dots (`.5.5`).
    fn next_number(&mut self) -> Option<f64> {
        self.skip_sep();
        let start = self.pos;
        if start >= self.bytes.len() {
            return None;
        }
        if matches!(self.bytes[self.pos], b'+' | b'-') {
            self.pos += 1;
        }
        let mut saw_digit = false;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            saw_digit = true;
            self.pos += 1;
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'.' {
            self.pos += 1;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                saw_digit = true;
                self.pos += 1;
            }
        }
        if !saw_digit {
            self.pos = start;
            return None;
        }
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'e' | b'E') {
            let exp_save = self.pos;
            self.pos += 1;
            if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
                self.pos += 1;
            }
            let mut exp_digits = false;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                exp_digits = true;
                self.pos += 1;
            }
            if !exp_digits {
                self.pos = exp_save;
            }
        }
        self.src[start..self.pos]
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    }
}

fn parse_number_list(s: &str) -> Vec<f64> {
    let mut reader = PathDataReader::new(s);
    let mut out = Vec::new();
    while let Some(v) = reader.next_number() {
        out.push(v);
    }
    out
}

/// Parse an SVG/CSS color string (`#RGB`, `#RRGGBB`, `rgb(...)`, `rgba(...)`, or named color).
pub fn parse_svg_color(raw: &str) -> Option<[u8; 3]> {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("transparent") {
        return None;
    }

    if let Some(hex) = s.strip_prefix('#') {
        let bytes = hex.as_bytes();
        return match bytes.len() {
            3 | 4 => {
                let r = hex_nibble(bytes[0])?;
                let g = hex_nibble(bytes[1])?;
                let b = hex_nibble(bytes[2])?;
                Some([r * 17, g * 17, b * 17])
            }
            6 | 8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some([r, g, b])
            }
            _ => None,
        };
    }

    let lower = s.to_ascii_lowercase();
    if let Some(inner) = lower
        .strip_prefix("rgb(")
        .or_else(|| lower.strip_prefix("rgba("))
        .and_then(|t| t.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner
            .split(|c: char| c == ',' || c == '/' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() >= 3 {
            let parse_ch = |tok: &str| -> Option<u8> {
                if let Some(pct) = tok.strip_suffix('%') {
                    let v = pct.parse::<f64>().ok()?;
                    Some((v.clamp(0.0, 100.0) * 255.0 / 100.0).round() as u8)
                } else {
                    let v = tok.parse::<f64>().ok()?;
                    Some(v.round().clamp(0.0, 255.0) as u8)
                }
            };
            return Some([
                parse_ch(parts[0])?,
                parse_ch(parts[1])?,
                parse_ch(parts[2])?,
            ]);
        }
    }

    match lower.as_str() {
        "black" => Some([0, 0, 0]),
        "white" => Some([255, 255, 255]),
        "red" => Some([255, 0, 0]),
        "crimson" => Some([220, 20, 60]),
        "darkred" => Some([139, 0, 0]),
        "firebrick" => Some([178, 34, 34]),
        "coral" => Some([255, 127, 80]),
        "tomato" => Some([255, 99, 71]),
        "salmon" => Some([250, 128, 114]),
        "orange" => Some([255, 165, 0]),
        "darkorange" => Some([255, 140, 0]),
        "gold" => Some([255, 215, 0]),
        "yellow" => Some([255, 255, 0]),
        "khaki" => Some([240, 230, 140]),
        "green" => Some([0, 128, 0]),
        "lime" => Some([0, 255, 0]),
        "forestgreen" => Some([34, 139, 34]),
        "darkgreen" => Some([0, 100, 0]),
        "seagreen" => Some([46, 139, 87]),
        "olive" => Some([128, 128, 0]),
        "teal" => Some([0, 128, 128]),
        "cyan" | "aqua" => Some([0, 255, 255]),
        "blue" => Some([0, 0, 255]),
        "navy" => Some([0, 0, 128]),
        "midnightblue" => Some([25, 25, 112]),
        "darkblue" => Some([0, 0, 139]),
        "royalblue" => Some([65, 105, 225]),
        "steelblue" => Some([70, 130, 180]),
        "skyblue" => Some([135, 206, 235]),
        "slateblue" => Some([106, 90, 205]),
        "indigo" => Some([75, 0, 130]),
        "purple" => Some([128, 0, 128]),
        "violet" => Some([238, 130, 238]),
        "lavender" => Some([230, 230, 250]),
        "magenta" | "fuchsia" => Some([255, 0, 255]),
        "pink" => Some([255, 192, 203]),
        "hotpink" => Some([255, 105, 180]),
        "brown" => Some([165, 42, 42]),
        "saddlebrown" => Some([139, 69, 19]),
        "sienna" => Some([160, 82, 45]),
        "maroon" => Some([128, 0, 0]),
        "tan" => Some([210, 180, 140]),
        "beige" => Some([245, 245, 220]),
        "ivory" => Some([255, 255, 240]),
        "linen" => Some([250, 240, 230]),
        "cream" | "cornsilk" => Some([255, 248, 220]),
        "gray" | "grey" => Some([128, 128, 128]),
        "darkgray" | "darkgrey" => Some([169, 169, 169]),
        "lightgray" | "lightgrey" => Some([211, 211, 211]),
        "silver" => Some([192, 192, 192]),
        "slategray" | "slategrey" => Some([112, 128, 144]),
        "darkslategray" | "darkslategrey" => Some([47, 79, 79]),
        "dimgray" | "dimgrey" => Some([105, 105, 105]),
        "charcoal" => Some([36, 38, 42]),
        _ => None,
    }
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
