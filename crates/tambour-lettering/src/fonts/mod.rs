//! True digitized stitch-column embroidery typography engine.
//!
//! Unlike outline vector fonts, every glyph here is authored as ordered embroidery
//! stitch columns (`GlyphStroke`) with explicit width modulation and junction overlaps
//! so satin columns lock together cleanly without fabric gaps.

mod accents;
mod atelier_block;
mod belfast_serif;
mod crest_monogram;
mod micro_and_sashiko;
mod tambour_script;

use std::f64::consts::PI;

use tambour_model::*;

use crate::geom_util::{dedupe_polyline, eval_cubic, eval_quad, tapered_satin_rail};

/// One ordered stitch stroke inside a normalized glyph (`y = 0.0` baseline, `y = 1.0` cap height).
#[derive(Debug, Clone)]
pub(crate) struct GlyphStroke {
    pub points: Vec<Point>,
    pub widths: Vec<f64>,
}

/// A complete digitized glyph definition in normalized em-height units.
#[derive(Debug, Clone)]
pub(crate) struct GlyphDef {
    pub advance: f64,
    pub strokes: Vec<GlyphStroke>,
}

/// Internal font selector for the 6 built-in Tambour stitch fonts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FontKind {
    AtelierBlock,
    BelfastSerif,
    TambourScript,
    CrestMonogram,
    MicroRun,
    SashikoGeo,
}

impl FontKind {
    pub fn from_id(id: &str) -> Self {
        match id.trim().to_ascii_lowercase().as_str() {
            "atelier_block" | "atelier-block" => Self::AtelierBlock,
            "belfast_serif" | "belfast-serif" => Self::BelfastSerif,
            "tambour_script" | "tambour-script" => Self::TambourScript,
            "crest_monogram" | "crest-monogram" => Self::CrestMonogram,
            "micro_run" | "micro-run" => Self::MicroRun,
            "sashiko_geo" | "sashiko-geo" => Self::SashikoGeo,
            _ => Self::AtelierBlock,
        }
    }

    /// Nominal satin column width as a fraction of cap height.
    fn stroke_ratio(self) -> f64 {
        match self {
            Self::AtelierBlock => 0.185,
            Self::BelfastSerif => 0.165,
            Self::TambourScript => 0.145,
            Self::CrestMonogram => 0.155,
            Self::MicroRun => 0.11,
            Self::SashikoGeo => 0.145,
        }
    }

    fn space_advance(self) -> f64 {
        match self {
            Self::TambourScript => 0.38,
            Self::CrestMonogram => 0.34,
            Self::MicroRun => 0.42,
            _ => 0.46,
        }
    }
}

/// Return metadata for all 6 built-in digitized stitch fonts.
pub fn list_fonts() -> Vec<FontInfo> {
    vec![
        FontInfo {
            id: "atelier_block".into(),
            name: "Atelier Block".into(),
            category: "Satin Sans".into(),
            min_height_mm: 8.0,
            max_height_mm: 60.0,
            recommended_stitch: "Satin".into(),
            description: "Bold geometric varsity satin sans with overlapping stroke junctions and optical kerning.".into(),
        },
        FontInfo {
            id: "belfast_serif".into(),
            name: "Belfast Serif".into(),
            category: "Satin Serif".into(),
            min_height_mm: 10.0,
            max_height_mm: 60.0,
            recommended_stitch: "Satin".into(),
            description: "Classic editorial satin serif with under-stitched horizontal serifs and modulated bowls.".into(),
        },
        FontInfo {
            id: "tambour_script".into(),
            name: "Tambour Script".into(),
            category: "Satin Script".into(),
            min_height_mm: 12.0,
            max_height_mm: 55.0,
            recommended_stitch: "Satin".into(),
            description: "Slanted flowing connected cursive with thick downstrokes and graceful entry/exit ligatures.".into(),
        },
        FontInfo {
            id: "crest_monogram".into(),
            name: "Crest Monogram".into(),
            category: "Heirloom Monogram".into(),
            min_height_mm: 14.0,
            max_height_mm: 70.0,
            recommended_stitch: "Satin".into(),
            description: "Ornate tapered diamond-shaped heirloom monogram with flared swells and center-letter rise.".into(),
        },
        FontInfo {
            id: "micro_run".into(),
            name: "Micro Run".into(),
            category: "Micro Running".into(),
            min_height_mm: 4.0,
            max_height_mm: 12.0,
            recommended_stitch: "TripleBean".into(),
            description: "Single-line open-counter running sans engineered for crisp 4–8 mm captions without buildup.".into(),
        },
        FontInfo {
            id: "sashiko_geo".into(),
            name: "Sashiko Geometric".into(),
            category: "Architectural Display".into(),
            min_height_mm: 10.0,
            max_height_mm: 60.0,
            recommended_stitch: "Satin".into(),
            description: "Architectural chamfered 45°/90° display font inspired by Japanese Sashiko craft.".into(),
        },
    ]
}

// ---------------------------------------------------------------------------
// Stroke builder helpers shared by all 6 font modules
// ---------------------------------------------------------------------------

pub(crate) fn s_line(x0: f64, y0: f64, x1: f64, y1: f64, w: f64) -> GlyphStroke {
    let steps = (((x1 - x0).hypot(y1 - y0) * 6.0).ceil() as usize).clamp(2, 10);
    let p0 = Point::new(x0, y0);
    let p1 = Point::new(x1, y1);
    let points: Vec<Point> = (0..=steps)
        .map(|i| p0.lerp(p1, i as f64 / steps as f64))
        .collect();
    let widths = vec![w; points.len()];
    GlyphStroke { points, widths }
}

/// Flared vertical/diagonal monogram stem (wider at ends or center belly).
pub(crate) fn s_flared(x0: f64, y0: f64, x1: f64, y1: f64, w_ends: f64, w_mid: f64) -> GlyphStroke {
    let steps = 10;
    let p0 = Point::new(x0, y0);
    let p1 = Point::new(x1, y1);
    let mut points = Vec::with_capacity(steps + 1);
    let mut widths = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let bell = (PI * t).sin();
        points.push(p0.lerp(p1, t));
        widths.push(w_ends + (w_mid - w_ends) * bell);
    }
    GlyphStroke { points, widths }
}

pub(crate) fn s_poly(pts: &[(f64, f64)], w: f64) -> GlyphStroke {
    let points: Vec<Point> = pts.iter().map(|&(x, y)| Point::new(x, y)).collect();
    let widths = vec![w; points.len()];
    GlyphStroke { points, widths }
}

pub(crate) fn s_quad(
    p0: (f64, f64),
    ctrl: (f64, f64),
    p2: (f64, f64),
    w0: f64,
    wm: f64,
    w2: f64,
    steps: usize,
) -> GlyphStroke {
    let n = steps.max(4);
    let a = Point::new(p0.0, p0.1);
    let b = Point::new(ctrl.0, ctrl.1);
    let c = Point::new(p2.0, p2.1);
    let mut points = Vec::with_capacity(n + 1);
    let mut widths = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f64 / n as f64;
        points.push(eval_quad(a, b, c, t));
        let u = 1.0 - t;
        widths.push(u * u * w0 + 2.0 * u * t * wm + t * t * w2);
    }
    GlyphStroke { points, widths }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn s_cubic(
    p0: (f64, f64),
    c1: (f64, f64),
    c2: (f64, f64),
    p3: (f64, f64),
    w0: f64,
    wm: f64,
    w3: f64,
    steps: usize,
) -> GlyphStroke {
    let n = steps.max(6);
    let a = Point::new(p0.0, p0.1);
    let b = Point::new(c1.0, c1.1);
    let c = Point::new(c2.0, c2.1);
    let d = Point::new(p3.0, p3.1);
    let mut points = Vec::with_capacity(n + 1);
    let mut widths = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f64 / n as f64;
        points.push(eval_cubic(a, b, c, d, t));
        let u = 1.0 - t;
        widths.push(u * u * w0 + 2.0 * u * t * wm + t * t * w3);
    }
    GlyphStroke { points, widths }
}

/// Elliptical arc with constant width. Angles in degrees (`0°` = right, `90°` = top).
#[allow(clippy::too_many_arguments)]
pub(crate) fn s_arc(
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    start_deg: f64,
    end_deg: f64,
    w: f64,
    steps: usize,
) -> GlyphStroke {
    s_arc_mod(cx, cy, rx, ry, start_deg, end_deg, w, w, steps)
}

/// Elliptical arc with calligraphic thick-vertical (`w_vert`) / thin-horizontal (`w_horiz`) contrast.
#[allow(clippy::too_many_arguments)]
pub(crate) fn s_arc_mod(
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    start_deg: f64,
    end_deg: f64,
    w_horiz: f64,
    w_vert: f64,
    steps: usize,
) -> GlyphStroke {
    let n = steps.max(6);
    let a0 = start_deg.to_radians();
    let a1 = end_deg.to_radians();
    let mut points = Vec::with_capacity(n + 1);
    let mut widths = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f64 / n as f64;
        let a = a0 + (a1 - a0) * t;
        let (sa, ca) = a.sin_cos();
        points.push(Point::new(cx + rx * ca, cy + ry * sa));
        // Tangent is (-rx sin a, ry cos a): vertical weight dominates when |cos a| is large.
        let vert_factor = ca * ca;
        widths.push(w_horiz + (w_vert - w_horiz) * vert_factor);
    }
    GlyphStroke { points, widths }
}

/// Crisp plump dot pill (for `i`, `j`, `.`, `:`, `!`, `?`, `·`).
pub(crate) fn s_dot(cx: f64, cy: f64, w: f64) -> GlyphStroke {
    s_line(cx, cy - 0.055, cx, cy + 0.055, w)
}

/// Slant all strokes of a glyph forward (italic/script shear around baseline `y = 0`).
pub(crate) fn slant_glyph(mut g: GlyphDef, shear: f64) -> GlyphDef {
    for stroke in &mut g.strokes {
        for p in &mut stroke.points {
            p.x += p.y * shear;
        }
    }
    g
}

// ---------------------------------------------------------------------------
// Optical kerning pairs (normalized em units)
// ---------------------------------------------------------------------------

fn kern_pair(kind: FontKind, left: char, right: char) -> f64 {
    if kind == FontKind::MicroRun {
        // Keep tiny running text well-separated for legibility.
        return match (left, right) {
            ('A', 'V') | ('V', 'A') | ('A', 'W') | ('W', 'A') | ('T', 'A') | ('A', 'T') => -0.04,
            _ => 0.0,
        };
    }
    let scale = match kind {
        FontKind::TambourScript => 0.65,
        FontKind::CrestMonogram => 0.85,
        FontKind::SashikoGeo => 0.75,
        _ => 1.0,
    };
    let base = match (left, right) {
        ('A', 'V') | ('V', 'A') | ('A', 'W') | ('W', 'A') | ('A', 'Y') | ('Y', 'A') => -0.10,
        ('A', 'T') | ('T', 'A') | ('L', 'T') | ('L', 'V') | ('L', 'W') | ('L', 'Y') => -0.09,
        ('F', 'A') | ('P', 'A') | ('T', 'O') | ('T', 'C') | ('T', 'G') | ('T', 'Q') => -0.07,
        ('V', 'O') | ('W', 'O') | ('Y', 'O') | ('K', 'O') | ('R', 'T') | ('R', 'V') => -0.05,
        ('A', 'v') | ('A', 'w') | ('A', 'y') | ('T', 'a') | ('T', 'e') | ('T', 'o') => -0.08,
        ('T', 'r') | ('T', 'u') | ('T', 'y') | ('V', 'a') | ('V', 'e') | ('V', 'o') => -0.07,
        ('W', 'a') | ('W', 'e') | ('W', 'o') | ('Y', 'a') | ('Y', 'e') | ('Y', 'o') => -0.07,
        ('F', 'a') | ('F', 'e') | ('F', 'o') | ('P', 'a') | ('P', 'e') | ('P', 'o') => -0.05,
        ('P', '.') | ('F', '.') | ('T', '.') | ('V', '.') | ('W', '.') | ('Y', '.') => -0.08,
        ('P', ',') | ('F', ',') | ('T', ',') | ('V', ',') | ('W', ',') | ('Y', ',') => -0.08,
        ('L', '\'') | ('A', '\'') | ('r', '.') | ('r', ',') | ('f', '.') => -0.06,
        ('1', '1') | ('7', '4') | ('4', '7') => -0.04,
        _ => 0.0,
    };
    base * scale
}

fn glyph_for(kind: FontKind, ch: char) -> GlyphDef {
    accents::composed_glyph(kind, ch).unwrap_or_else(|| base_glyph(kind, ch))
}

/// Glyph drawn directly by the font, without accent composition.
fn base_glyph(kind: FontKind, ch: char) -> GlyphDef {
    match kind {
        FontKind::AtelierBlock => atelier_block::glyph(ch),
        FontKind::BelfastSerif => belfast_serif::glyph(ch),
        FontKind::TambourScript => tambour_script::glyph(ch),
        FontKind::CrestMonogram => crest_monogram::glyph(ch),
        FontKind::MicroRun => micro_and_sashiko::micro_glyph(ch),
        FontKind::SashikoGeo => micro_and_sashiko::sashiko_glyph(ch),
    }
}

/// Apply classic heirloom diamond/oval monogram taper for `CrestMonogram`:
/// center glyph stands tall at 100%, outer glyphs taper smoothly toward outer edges.
fn apply_monogram_shaping(
    x_norm: f64,
    y_norm: f64,
    char_idx: usize,
    total_chars: usize,
    total_w: f64,
    height_mm: f64,
) -> (f64, f64, f64) {
    if !(2..=5).contains(&total_chars) || total_w <= 1e-6 {
        return (x_norm, y_norm, 1.0);
    }
    let _ = char_idx;
    // Normalized radial distance u in [-1, 1] across the monogram width.
    let u = (x_norm / (total_w * 0.5)).clamp(-1.0, 1.0);
    // Smooth diamond-oval envelope: 1.0 at center, 0.72 at outer edges.
    let env = 1.0 - 0.28 * u.abs().powf(1.35);
    let y_mid = 0.5 * height_mm;
    let y_shaped = y_mid + (y_norm - y_mid) * env;
    (x_norm, y_shaped, 0.85 + 0.15 * env)
}

/// Map local centered text point `(lx, ly)` (mm, centered at `(0, 0)`) through `TextEnvelope`,
/// then rotate by `rotation_rad` and translate to `origin`.
/// Returns `(world_point, local_width_scale)`.
fn apply_envelope(
    lx: f64,
    ly: f64,
    total_w: f64,
    height_mm: f64,
    envelope: TextEnvelope,
    origin: Point,
    rot_rad: f64,
) -> (Point, f64) {
    let (local_pt, w_scale) = match envelope {
        TextEnvelope::Straight => (Point::new(lx, ly), 1.0),
        TextEnvelope::ArcUp { radius_mm } => {
            let r_base = radius_mm.abs().max(height_mm * 0.9);
            let theta = 0.5 * PI - lx / r_base;
            let r = (r_base + ly).max(1.0);
            (Point::new(r * theta.cos(), r * theta.sin()), 1.0)
        }
        TextEnvelope::ArcDown { radius_mm } => {
            let r_base = radius_mm.abs().max(height_mm * 0.9);
            let theta = -0.5 * PI + lx / r_base;
            // +ly moves inward toward center so letters stand upright along the lower arc.
            let r = (r_base - ly).max(1.0);
            (Point::new(r * theta.cos(), r * theta.sin()), 1.0)
        }
        TextEnvelope::Circle { radius_mm } => {
            let r_base = radius_mm.abs().max(height_mm * 0.9);
            let max_arc = 2.0 * PI * r_base * 0.94;
            let compress = if total_w > max_arc && total_w > 1e-6 {
                max_arc / total_w
            } else {
                1.0
            };
            let theta = 0.5 * PI - (lx * compress) / r_base;
            let r = (r_base + ly).max(1.0);
            (
                Point::new(r * theta.cos(), r * theta.sin()),
                compress.max(0.65),
            )
        }
        TextEnvelope::Wave {
            amplitude_mm,
            cycles,
        } => {
            let span = total_w.max(height_mm).max(1.0);
            let freq = 2.0 * PI * cycles / span;
            let phase = (lx + 0.5 * span) * freq;
            let wy = amplitude_mm * phase.sin();
            let slope = amplitude_mm * freq * phase.cos();
            let inv_len = 1.0 / (1.0 + slope * slope).sqrt();
            // Unit normal pointing generally +Y perpendicular to wave tangent (1, slope).
            let nx = -slope * inv_len;
            let ny = inv_len;
            (Point::new(lx + nx * ly, wy + ny * ly), 1.0)
        }
        TextEnvelope::Pennant { taper } => {
            let span = total_w.max(1.0);
            let u = ((lx + 0.5 * span) / span).clamp(0.0, 1.0);
            let t = taper.clamp(-0.75, 0.75);
            let scale_y = if t >= 0.0 {
                (1.0 - t * u).clamp(0.28, 1.5)
            } else {
                (1.0 + t * (1.0 - u)).clamp(0.28, 1.5)
            };
            (Point::new(lx, ly * scale_y), scale_y.sqrt())
        }
    };

    let world = local_pt.rotate(rot_rad).add(origin);
    (world, w_scale)
}

/// Expand a `Text` `StitchObject` into primitive `Satin` or `Run` `StitchObject`s.
pub fn expand_text(obj: &StitchObject) -> Vec<StitchObject> {
    let ObjectGeometry::Text {
        text,
        font_id,
        height_mm,
        letter_spacing_mm,
        envelope,
        origin,
        rotation_deg,
        stitch_mode,
    } = &obj.geometry
    else {
        return Vec::new();
    };

    if text.trim().is_empty() {
        return Vec::new();
    }

    let kind = FontKind::from_id(font_id);
    let h = height_mm.abs().clamp(3.0, 120.0);
    let rot_rad = rotation_deg.to_radians();
    let lines: Vec<&str> = text.lines().collect();
    let line_count = lines.len().max(1);
    let line_pitch = h * 1.32;

    // Effective stitching mode: `micro_run` uses crisp running/triple-bean at tiny heights
    // so default Text objects with `micro_run` never pile up thick satin at 5 mm.
    let effective_mode = match (kind, *stitch_mode) {
        (FontKind::MicroRun, TextStitchMode::Satin) if h <= 10.5 => TextStitchMode::TripleBean,
        (_, mode) => mode,
    };

    let base_satin_w = (h * kind.stroke_ratio()).clamp(1.15, 7.2);
    let mut out = Vec::new();
    let mut seq = 0usize;

    for (line_idx, line) in lines.iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            continue;
        }
        let line_y_offset = ((line_count - 1) as f64 * 0.5 - line_idx as f64) * line_pitch;

        // First pass: collect glyphs and compute x positions with optical kerning.
        let mut laid_out: Vec<(char, f64, GlyphDef)> = Vec::with_capacity(chars.len());
        let mut cursor_x = 0.0;
        let mut prev_ch: Option<char> = None;

        for &ch in &chars {
            if ch.is_whitespace() {
                cursor_x += kind.space_advance() * h + *letter_spacing_mm;
                prev_ch = None;
                continue;
            }
            if let Some(prev) = prev_ch {
                cursor_x += kern_pair(kind, prev, ch) * h;
            }
            let glyph = glyph_for(kind, ch);
            let adv = glyph.advance * h;
            laid_out.push((ch, cursor_x, glyph));
            cursor_x += adv + *letter_spacing_mm;
            prev_ch = Some(ch);
        }

        if laid_out.is_empty() {
            continue;
        }

        // Remove trailing letter spacing for exact horizontal centering.
        let total_w = (cursor_x - *letter_spacing_mm).max(0.1);
        let half_w = total_w * 0.5;
        let mid_y = h * 0.5;
        let visible_chars = laid_out.len();

        for (char_idx, (ch, gx, glyph)) in laid_out.into_iter().enumerate() {
            for stroke in glyph.strokes {
                if stroke.points.len() < 2 {
                    continue;
                }

                // Scale stroke points to mm and densify smoothly for curved envelopes.
                let mut mm_pts = Vec::with_capacity(stroke.points.len());
                let mut mm_ws = Vec::with_capacity(stroke.widths.len());
                let needs_dense = !matches!(envelope, TextEnvelope::Straight);
                let sub_step = if needs_dense {
                    (h * 0.08).clamp(0.45, 1.5)
                } else {
                    (h * 0.25).clamp(1.2, 4.0)
                };

                for seg_i in 0..(stroke.points.len() - 1) {
                    let a_norm = stroke.points[seg_i];
                    let b_norm = stroke.points[seg_i + 1];
                    let a = Point::new(gx + a_norm.x * h - half_w, a_norm.y * h);
                    let b = Point::new(gx + b_norm.x * h - half_w, b_norm.y * h);
                    let wa = stroke.widths.get(seg_i).copied().unwrap_or(1.0);
                    let wb = stroke.widths.get(seg_i + 1).copied().unwrap_or(wa);
                    let d = a.dist(b);
                    let steps = (d / sub_step).ceil().max(1.0) as usize;
                    let start_j = if seg_i == 0 { 0 } else { 1 };
                    for j in start_j..=steps {
                        let t = j as f64 / steps as f64;
                        let p = a.lerp(b, t);
                        let w_mul = wa + (wb - wa) * t;
                        mm_pts.push(p);
                        mm_ws.push(w_mul);
                    }
                }

                let mut world_pts = Vec::with_capacity(mm_pts.len());
                let mut world_ws = Vec::with_capacity(mm_ws.len());

                for (p, w_mul) in mm_pts.into_iter().zip(mm_ws) {
                    let (sx, sy, mono_w) = if kind == FontKind::CrestMonogram {
                        apply_monogram_shaping(p.x, p.y, char_idx, visible_chars, total_w, h)
                    } else {
                        (p.x, p.y, 1.0)
                    };
                    let lx = sx;
                    let ly = (sy - mid_y) + line_y_offset;
                    let (wp, env_w) =
                        apply_envelope(lx, ly, total_w, h, *envelope, *origin, rot_rad);
                    world_pts.push(wp);
                    world_ws.push((base_satin_w * w_mul * mono_w * env_w).clamp(0.85, 8.5));
                }

                let clean_pts = dedupe_polyline(&world_pts, 0.02);
                if clean_pts.len() < 2 {
                    continue;
                }

                let geometry = match effective_mode {
                    TextStitchMode::Satin => {
                        let rail = tapered_satin_rail(&world_pts, &world_ws, true);
                        ObjectGeometry::Satin { rail }
                    }
                    TextStitchMode::Running => ObjectGeometry::Run {
                        path: BezierPath::from_polyline(&clean_pts, false),
                        style: RunStyle::Single,
                        width_mm: 0.4,
                    },
                    TextStitchMode::TripleBean => ObjectGeometry::Run {
                        path: BezierPath::from_polyline(&clean_pts, false),
                        style: RunStyle::TripleBean,
                        width_mm: 0.7,
                    },
                };

                let mut params = obj.params.clone();
                if matches!(
                    effective_mode,
                    TextStitchMode::Running | TextStitchMode::TripleBean
                ) {
                    params.underlay.clear();
                    params.pull_comp_mm = 0.0;
                    if h <= 7.0 {
                        params.stitch_length_mm = params.stitch_length_mm.min(1.6);
                    }
                } else if h < 12.0 {
                    // Smaller satin lettering stitches cleaner with CenterRun only.
                    params.underlay = vec![UnderlayKind::CenterRun];
                }

                out.push(StitchObject {
                    id: format!("{}_g{seq}", obj.id),
                    name: format!("{} ({ch})", obj.name),
                    thread_id: obj.thread_id.clone(),
                    visible: obj.visible,
                    locked: obj.locked,
                    group: Some(obj.id.clone()),
                    geometry,
                    params,
                });
                seq += 1;
            }
        }
    }

    out
}
