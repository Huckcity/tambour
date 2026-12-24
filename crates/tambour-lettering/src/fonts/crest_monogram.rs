//! **Crest Monogram** — Ornate tapered heirloom diamond/oval monogram font (14–70 mm).
//!
//! Designed for 1–3 letter monograms (`"E·M·H"`, `"A·G·B"`): combines bracketed serifs,
//! subtly flared calligraphic stems (`s_flared`), central heraldic stem spurs, and an
//! automatic diamond-oval vertical envelope in `fonts::expand_text` so outer letters taper
//! gracefully while the center initial rises proud.

use super::{GlyphDef, GlyphStroke, s_arc_mod, s_cubic, s_dot, s_flared, s_line, s_quad};

fn mono_serif(cx: f64, y: f64, half_w: f64) -> GlyphStroke {
    s_line(cx - half_w, y, cx + half_w, y, 0.58)
}

fn stem_spur(cx: f64, cy: f64) -> GlyphStroke {
    s_line(cx - 0.08, cy, cx + 0.08, cy, 0.52)
}

pub(crate) fn glyph(ch: char) -> GlyphDef {
    // Monogram style renders lowercase as refined small-caps / uppercase display.
    let c = if ch.is_ascii_lowercase() {
        ch.to_ascii_uppercase()
    } else {
        ch
    };
    match c {
        'A' => GlyphDef {
            advance: 0.80,
            strokes: vec![
                mono_serif(0.11, 0.03, 0.10),
                mono_serif(0.69, 0.03, 0.10),
                s_line(0.18, 0.34, 0.61, 0.34, 0.60),
                s_flared(0.11, 0.02, 0.40, 1.00, 0.74, 0.86),
                s_flared(0.40, 1.00, 0.69, 0.02, 1.16, 1.02),
            ],
        },
        'B' => GlyphDef {
            advance: 0.76,
            strokes: vec![
                mono_serif(0.16, 0.97, 0.12),
                mono_serif(0.16, 0.03, 0.12),
                stem_spur(0.16, 0.52),
                s_line(0.14, 0.96, 0.42, 0.96, 0.62),
                s_arc_mod(0.42, 0.74, 0.22, 0.22, 90.0, -90.0, 0.60, 1.14, 12),
                s_line(0.44, 0.52, 0.14, 0.52, 0.58),
                s_arc_mod(0.45, 0.28, 0.24, 0.24, 90.0, -90.0, 0.62, 1.18, 12),
                s_line(0.45, 0.04, 0.14, 0.04, 0.64),
                s_flared(0.16, 0.02, 0.16, 0.98, 1.16, 1.02),
            ],
        },
        'C' => GlyphDef {
            advance: 0.76,
            strokes: vec![
                s_line(0.65, 0.97, 0.65, 0.74, 0.62),
                s_line(0.65, 0.24, 0.65, 0.05, 0.58),
                s_arc_mod(0.42, 0.50, 0.32, 0.46, 34.0, 326.0, 0.60, 1.22, 20),
            ],
        },
        'D' => GlyphDef {
            advance: 0.78,
            strokes: vec![
                mono_serif(0.16, 0.97, 0.12),
                mono_serif(0.16, 0.03, 0.12),
                stem_spur(0.16, 0.50),
                s_line(0.14, 0.96, 0.35, 0.96, 0.62),
                s_arc_mod(0.35, 0.50, 0.35, 0.46, 90.0, -90.0, 0.62, 1.22, 18),
                s_line(0.35, 0.04, 0.14, 0.04, 0.64),
                s_flared(0.16, 0.02, 0.16, 0.98, 1.16, 1.02),
            ],
        },
        'E' => GlyphDef {
            advance: 0.70,
            strokes: vec![
                mono_serif(0.16, 0.97, 0.12),
                mono_serif(0.16, 0.03, 0.12),
                s_line(0.63, 0.98, 0.63, 0.78, 0.60),
                s_line(0.52, 0.62, 0.52, 0.42, 0.56),
                s_line(0.64, 0.23, 0.64, 0.02, 0.62),
                s_line(0.14, 0.96, 0.64, 0.96, 0.64),
                s_line(0.14, 0.52, 0.53, 0.52, 0.60),
                s_line(0.14, 0.04, 0.65, 0.04, 0.66),
                s_flared(0.16, 0.02, 0.16, 0.98, 1.18, 1.02),
            ],
        },
        'F' => GlyphDef {
            advance: 0.66,
            strokes: vec![
                mono_serif(0.16, 0.97, 0.12),
                mono_serif(0.16, 0.03, 0.13),
                s_line(0.60, 0.98, 0.60, 0.78, 0.60),
                s_line(0.50, 0.61, 0.50, 0.41, 0.56),
                s_line(0.14, 0.96, 0.61, 0.96, 0.64),
                s_line(0.14, 0.51, 0.51, 0.51, 0.60),
                s_flared(0.16, 0.02, 0.16, 0.98, 1.18, 1.02),
            ],
        },
        'G' => GlyphDef {
            advance: 0.80,
            strokes: vec![
                s_line(0.66, 0.97, 0.66, 0.74, 0.62),
                mono_serif(0.66, 0.46, 0.11),
                s_arc_mod(0.42, 0.50, 0.31, 0.46, 36.0, 348.0, 0.60, 1.22, 20),
                s_line(0.48, 0.46, 0.74, 0.46, 0.62),
                s_flared(0.66, 0.48, 0.66, 0.04, 1.08, 0.96),
            ],
        },
        'H' => GlyphDef {
            advance: 0.82,
            strokes: vec![
                mono_serif(0.16, 0.97, 0.12),
                mono_serif(0.16, 0.03, 0.12),
                mono_serif(0.66, 0.97, 0.12),
                mono_serif(0.66, 0.03, 0.12),
                s_line(0.14, 0.52, 0.68, 0.52, 0.62),
                s_dot(0.41, 0.52, 0.78),
                s_flared(0.16, 0.02, 0.16, 0.98, 1.18, 1.02),
                s_flared(0.66, 0.02, 0.66, 0.98, 1.18, 1.02),
            ],
        },
        'I' => GlyphDef {
            advance: 0.44,
            strokes: vec![
                mono_serif(0.22, 0.97, 0.15),
                mono_serif(0.22, 0.03, 0.15),
                stem_spur(0.22, 0.50),
                s_flared(0.22, 0.02, 0.22, 0.98, 1.20, 1.04),
            ],
        },
        'J' => GlyphDef {
            advance: 0.58,
            strokes: vec![
                mono_serif(0.44, 0.97, 0.13),
                s_arc_mod(0.25, 0.24, 0.19, 0.20, 192.0, 360.0, 0.64, 1.12, 12),
                s_flared(0.44, 0.22, 0.44, 0.98, 1.18, 1.04),
            ],
        },
        'K' => GlyphDef {
            advance: 0.78,
            strokes: vec![
                mono_serif(0.16, 0.97, 0.12),
                mono_serif(0.16, 0.03, 0.12),
                mono_serif(0.65, 0.97, 0.10),
                mono_serif(0.67, 0.03, 0.11),
                s_line(0.65, 0.97, 0.18, 0.46, 0.72),
                s_flared(0.28, 0.56, 0.67, 0.02, 1.16, 1.02),
                s_flared(0.16, 0.02, 0.16, 0.98, 1.18, 1.02),
            ],
        },
        'L' => GlyphDef {
            advance: 0.68,
            strokes: vec![
                mono_serif(0.16, 0.97, 0.12),
                mono_serif(0.16, 0.03, 0.12),
                stem_spur(0.16, 0.50),
                s_line(0.62, 0.24, 0.62, 0.02, 0.62),
                s_line(0.14, 0.04, 0.63, 0.04, 0.66),
                s_flared(0.16, 0.02, 0.16, 0.98, 1.18, 1.02),
            ],
        },
        'M' => GlyphDef {
            advance: 0.94,
            strokes: vec![
                mono_serif(0.14, 0.97, 0.11),
                mono_serif(0.14, 0.03, 0.11),
                mono_serif(0.80, 0.97, 0.11),
                mono_serif(0.80, 0.03, 0.11),
                s_flared(0.14, 0.02, 0.14, 0.98, 0.90, 0.80),
                s_flared(0.16, 0.97, 0.47, 0.16, 1.12, 1.00),
                s_line(0.47, 0.16, 0.78, 0.97, 0.74),
                s_flared(0.80, 0.98, 0.80, 0.02, 1.18, 1.04),
            ],
        },
        'N' => GlyphDef {
            advance: 0.80,
            strokes: vec![
                mono_serif(0.15, 0.97, 0.11),
                mono_serif(0.15, 0.03, 0.12),
                mono_serif(0.65, 0.97, 0.12),
                s_flared(0.15, 0.02, 0.15, 0.98, 0.86, 0.78),
                s_flared(0.17, 0.96, 0.64, 0.04, 1.16, 1.06),
                s_flared(0.65, 0.02, 0.65, 0.98, 0.86, 0.78),
            ],
        },
        'O' => GlyphDef {
            advance: 0.84,
            strokes: vec![
                s_arc_mod(0.42, 0.50, 0.33, 0.46, 86.0, 274.0, 0.58, 1.24, 16),
                s_arc_mod(0.42, 0.50, 0.33, 0.46, 266.0, 454.0, 0.58, 1.24, 16),
            ],
        },
        'P' => GlyphDef {
            advance: 0.72,
            strokes: vec![
                mono_serif(0.16, 0.97, 0.12),
                mono_serif(0.16, 0.03, 0.13),
                s_line(0.14, 0.96, 0.41, 0.96, 0.62),
                s_arc_mod(0.41, 0.72, 0.24, 0.24, 90.0, -90.0, 0.60, 1.16, 14),
                s_line(0.41, 0.48, 0.14, 0.48, 0.60),
                s_flared(0.16, 0.02, 0.16, 0.98, 1.18, 1.02),
            ],
        },
        'Q' => GlyphDef {
            advance: 0.84,
            strokes: vec![
                s_arc_mod(0.42, 0.50, 0.33, 0.46, 86.0, 274.0, 0.58, 1.24, 16),
                s_arc_mod(0.42, 0.50, 0.33, 0.46, 266.0, 454.0, 0.58, 1.24, 16),
                s_quad(
                    (0.44, 0.20),
                    (0.60, 0.0),
                    (0.80, -0.06),
                    0.78,
                    1.04,
                    0.66,
                    8,
                ),
            ],
        },
        'R' => GlyphDef {
            advance: 0.76,
            strokes: vec![
                mono_serif(0.16, 0.97, 0.12),
                mono_serif(0.16, 0.03, 0.12),
                mono_serif(0.67, 0.03, 0.10),
                s_line(0.14, 0.96, 0.41, 0.96, 0.62),
                s_arc_mod(0.41, 0.72, 0.23, 0.24, 90.0, -90.0, 0.60, 1.14, 14),
                s_line(0.41, 0.48, 0.14, 0.48, 0.58),
                s_quad(
                    (0.36, 0.49),
                    (0.54, 0.28),
                    (0.66, 0.02),
                    0.96,
                    1.16,
                    1.06,
                    8,
                ),
                s_flared(0.16, 0.02, 0.16, 0.98, 1.18, 1.02),
            ],
        },
        'S' => GlyphDef {
            advance: 0.70,
            strokes: vec![
                s_line(0.60, 0.97, 0.60, 0.76, 0.60),
                s_line(0.10, 0.24, 0.10, 0.03, 0.60),
                s_cubic(
                    (0.58, 0.86),
                    (0.46, 1.02),
                    (0.10, 0.96),
                    (0.12, 0.74),
                    0.64,
                    0.70,
                    1.10,
                    10,
                ),
                s_cubic(
                    (0.12, 0.75),
                    (0.16, 0.52),
                    (0.60, 0.52),
                    (0.61, 0.27),
                    1.10,
                    1.20,
                    1.10,
                    10,
                ),
                s_cubic(
                    (0.61, 0.28),
                    (0.61, 0.02),
                    (0.22, 0.0),
                    (0.10, 0.16),
                    1.10,
                    0.68,
                    0.64,
                    10,
                ),
            ],
        },
        'T' => GlyphDef {
            advance: 0.76,
            strokes: vec![
                mono_serif(0.38, 0.03, 0.15),
                stem_spur(0.38, 0.50),
                s_line(0.06, 0.98, 0.06, 0.78, 0.60),
                s_line(0.70, 0.98, 0.70, 0.78, 0.60),
                s_line(0.05, 0.96, 0.71, 0.96, 0.66),
                s_flared(0.38, 0.02, 0.38, 0.96, 1.20, 1.04),
            ],
        },
        'U' => GlyphDef {
            advance: 0.78,
            strokes: vec![
                mono_serif(0.15, 0.97, 0.12),
                mono_serif(0.63, 0.97, 0.12),
                s_flared(0.15, 0.98, 0.15, 0.32, 1.18, 1.04),
                s_arc_mod(0.39, 0.32, 0.24, 0.27, 180.0, 360.0, 0.62, 1.10, 14),
                s_flared(0.63, 0.32, 0.63, 0.98, 0.86, 0.78),
            ],
        },
        'V' => GlyphDef {
            advance: 0.78,
            strokes: vec![
                mono_serif(0.11, 0.97, 0.11),
                mono_serif(0.67, 0.97, 0.11),
                s_flared(0.11, 0.98, 0.39, 0.02, 1.18, 1.04),
                s_line(0.40, 0.02, 0.67, 0.98, 0.74),
            ],
        },
        'W' => GlyphDef {
            advance: 0.98,
            strokes: vec![
                mono_serif(0.09, 0.97, 0.10),
                mono_serif(0.89, 0.97, 0.10),
                s_flared(0.09, 0.98, 0.28, 0.02, 1.12, 1.00),
                s_line(0.29, 0.02, 0.49, 0.76, 0.72),
                s_flared(0.49, 0.76, 0.69, 0.02, 1.10, 0.98),
                s_line(0.70, 0.02, 0.89, 0.98, 0.72),
            ],
        },
        'X' => GlyphDef {
            advance: 0.76,
            strokes: vec![
                mono_serif(0.12, 0.97, 0.11),
                mono_serif(0.64, 0.97, 0.11),
                mono_serif(0.12, 0.03, 0.11),
                mono_serif(0.64, 0.03, 0.11),
                s_line(0.12, 0.02, 0.64, 0.98, 0.74),
                s_flared(0.12, 0.98, 0.64, 0.02, 1.18, 1.06),
            ],
        },
        'Y' => GlyphDef {
            advance: 0.74,
            strokes: vec![
                mono_serif(0.11, 0.97, 0.11),
                mono_serif(0.63, 0.97, 0.11),
                mono_serif(0.37, 0.03, 0.14),
                s_flared(0.37, 0.02, 0.37, 0.48, 1.18, 1.04),
                s_flared(0.11, 0.98, 0.37, 0.46, 1.14, 1.00),
                s_line(0.63, 0.98, 0.37, 0.46, 0.72),
            ],
        },
        'Z' => GlyphDef {
            advance: 0.70,
            strokes: vec![
                s_line(0.09, 0.98, 0.09, 0.78, 0.60),
                s_line(0.61, 0.23, 0.61, 0.02, 0.62),
                s_line(0.08, 0.96, 0.62, 0.96, 0.66),
                s_flared(0.60, 0.95, 0.10, 0.05, 1.16, 1.04),
                s_line(0.08, 0.04, 0.62, 0.04, 0.66),
            ],
        },
        '·' => GlyphDef {
            advance: 0.38,
            strokes: vec![
                // Ornate diamond monogram separator!
                s_line(0.11, 0.50, 0.19, 0.59, 0.58),
                s_line(0.19, 0.59, 0.27, 0.50, 0.58),
                s_line(0.27, 0.50, 0.19, 0.41, 0.58),
                s_line(0.19, 0.41, 0.11, 0.50, 0.58),
            ],
        },
        _ => super::belfast_serif::glyph(c),
    }
}
