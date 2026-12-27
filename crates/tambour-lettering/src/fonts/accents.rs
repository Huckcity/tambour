//! Accented letters for names: each one is a base glyph plus stitched mark strokes,
//! so every built-in font covers Irish, French, Spanish, German, Nordic, Polish, Czech and
//! Turkish names without a separate drawing per font.

use tambour_model::Point;

use super::{FontKind, GlyphDef, GlyphStroke, base_glyph, s_arc, s_dot, s_line, s_poly};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Acute,
    Grave,
    Circumflex,
    Caron,
    Tilde,
    Diaeresis,
    DoubleAcute,
    Ring,
    Macron,
    Breve,
    DotAbove,
    Cedilla,
    Ogonek,
    Slash,
    Bar,
}

/// Split a precomposed letter into its plain letter and mark.
fn decompose(ch: char) -> Option<(char, Mark)> {
    const TABLE: &[(Mark, &str, &str)] = &[
        (
            Mark::Acute,
            "ÁÉÍÓÚÝĆŃŚŹĹŔáéíóúýćńśźĺŕ",
            "AEIOUYCNSZLRaeiouycnszlr",
        ),
        (Mark::Grave, "ÀÈÌÒÙàèìòù", "AEIOUaeiou"),
        (Mark::Circumflex, "ÂÊÎÔÛŴŶâêîôûŵŷ", "AEIOUWYaeiouwy"),
        (Mark::Caron, "ČĎĚŇŘŠŤŽčďěňřšťž", "CDENRSTZcdenrstz"),
        (Mark::Tilde, "ÃÑÕãñõ", "ANOano"),
        (Mark::Diaeresis, "ÄËÏÖÜŸäëïöüÿ", "AEIOUYaeiouy"),
        (Mark::DoubleAcute, "ŐŰőű", "OUou"),
        (Mark::Ring, "ÅŮåů", "AUau"),
        (Mark::Macron, "ĀĒĪŌŪāēīōū", "AEIOUaeiou"),
        (Mark::Breve, "ĂĞăğ", "AGag"),
        (Mark::DotAbove, "ĖİŻĊĠėżċġ", "EIZCGezcg"),
        (Mark::Cedilla, "ÇŞȘŢȚçşșţț", "CSSTTcsstt"),
        (Mark::Ogonek, "ĄĘĮŲąęįų", "AEIUaeiu"),
        (Mark::Slash, "ØŁøł", "OLol"),
        (Mark::Bar, "ĐÐđ", "DDd"),
    ];
    TABLE.iter().find_map(|(mark, from, to)| {
        let at = from.chars().position(|c| c == ch)?;
        Some((to.chars().nth(at)?, *mark))
    })
}

/// Curly quotes and dashes that phones and spreadsheets substitute for the plain keys.
fn plain_punctuation(ch: char) -> char {
    match ch {
        '’' | '‘' | 'ʼ' | '`' | '´' => '\'',
        '‐' | '‑' | '–' | '—' => '-',
        other => other,
    }
}

fn extent(strokes: &[GlyphStroke]) -> (f64, f64, f64, f64) {
    let mut b = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in strokes.iter().flat_map(|s| &s.points) {
        b = (b.0.min(p.x), b.1.max(p.x), b.2.min(p.y), b.3.max(p.y));
    }
    b
}

/// Place two glyphs side by side (`ß` -> `ss`, `æ` -> `ae`).
fn pair(kind: FontKind, a: char, b: char) -> GlyphDef {
    let mut left = base_glyph(kind, a);
    let right = base_glyph(kind, b);
    for mut stroke in right.strokes {
        for p in &mut stroke.points {
            *p = Point::new(p.x + left.advance, p.y);
        }
        left.strokes.push(stroke);
    }
    left.advance += right.advance;
    left
}

/// Glyph for a letter the fonts do not draw directly, or `None` for plain characters.
pub(crate) fn composed_glyph(kind: FontKind, ch: char) -> Option<GlyphDef> {
    match ch {
        'ß' => return Some(pair(kind, 's', 's')),
        'Æ' => return Some(pair(kind, 'A', 'E')),
        'æ' => return Some(pair(kind, 'a', 'e')),
        'Œ' => return Some(pair(kind, 'O', 'E')),
        'œ' => return Some(pair(kind, 'o', 'e')),
        'Þ' => return Some(pair(kind, 'T', 'h')),
        'þ' => return Some(pair(kind, 't', 'h')),
        'ð' => return Some(base_glyph(kind, 'd')),
        'ı' => {
            let mut g = base_glyph(kind, 'i');
            drop_dot(&mut g);
            return Some(g);
        }
        _ => {}
    }
    let plain = plain_punctuation(ch);
    if plain != ch {
        return Some(base_glyph(kind, plain));
    }

    let (base, mark) = decompose(ch)?;
    let mut g = base_glyph(kind, base);
    let above = !matches!(mark, Mark::Cedilla | Mark::Ogonek | Mark::Slash | Mark::Bar);
    if base == 'i' && above {
        drop_dot(&mut g);
    }
    if g.strokes.is_empty() {
        return Some(g);
    }

    let (x0, x1, y0, y1) = extent(&g.strokes);
    let cx = 0.5 * (x0 + x1);
    // Marks sit clear of the letter so satin columns do not pile up where they meet.
    let lo = y1 + 0.17;
    let hi = lo + 0.15;
    let mid = 0.5 * (lo + hi);
    let w = 0.62;
    let marks = match mark {
        Mark::Acute => vec![s_line(cx - 0.06, lo, cx + 0.10, hi, w)],
        Mark::Grave => vec![s_line(cx - 0.10, hi, cx + 0.06, lo, w)],
        Mark::Circumflex => vec![s_poly(&[(cx - 0.15, lo), (cx, hi), (cx + 0.15, lo)], w)],
        Mark::Caron => vec![s_poly(&[(cx - 0.15, hi), (cx, lo), (cx + 0.15, hi)], w)],
        Mark::Tilde => vec![s_poly(
            &[
                (cx - 0.18, mid - 0.04),
                (cx - 0.09, mid + 0.04),
                (cx + 0.09, mid - 0.04),
                (cx + 0.18, mid + 0.04),
            ],
            w,
        )],
        Mark::Diaeresis => vec![s_dot(cx - 0.14, mid, 0.8), s_dot(cx + 0.14, mid, 0.8)],
        Mark::DoubleAcute => vec![
            s_line(cx - 0.15, lo, cx - 0.05, hi, w),
            s_line(cx + 0.07, lo, cx + 0.17, hi, w),
        ],
        Mark::Ring => vec![s_arc(cx, mid + 0.03, 0.10, 0.10, 0.0, 360.0, 0.5, 14)],
        Mark::Macron => vec![s_line(cx - 0.15, mid, cx + 0.15, mid, w)],
        Mark::Breve => vec![s_arc(cx, hi, 0.15, 0.13, 180.0, 360.0, w, 8)],
        Mark::DotAbove => vec![s_dot(cx, mid, 0.85)],
        Mark::Cedilla => vec![s_poly(
            &[
                (cx, y0 - 0.12),
                (cx + 0.08, y0 - 0.22),
                (cx - 0.07, y0 - 0.30),
            ],
            0.55,
        )],
        Mark::Ogonek => vec![s_poly(
            &[
                (x1 - 0.06, y0 - 0.11),
                (x1 - 0.12, y0 - 0.22),
                (x1 + 0.03, y0 - 0.28),
            ],
            0.55,
        )],
        Mark::Slash if base == 'O' || base == 'o' => {
            vec![s_line(x0 - 0.03, y0 - 0.05, x1 + 0.03, y1 + 0.05, 0.5)]
        }
        Mark::Slash => {
            // The stem of L/l is its leftmost upright.
            let stem = if base == 'l' { cx } else { x0 };
            let y = 0.52;
            vec![s_line(stem - 0.13, y - 0.07, stem + 0.17, y + 0.09, 0.55)]
        }
        Mark::Bar if base == 'D' => vec![s_line(x0 - 0.12, 0.5, x0 + 0.22, 0.5, 0.55)],
        Mark::Bar => vec![s_line(x1 - 0.22, 0.82, x1 + 0.10, 0.82, 0.5)],
    };
    g.strokes.extend(marks);
    Some(g)
}

/// Remove the dot of an `i` (a short stroke floating above the stem).
fn drop_dot(g: &mut GlyphDef) {
    if g.strokes.len() > 1 {
        g.strokes.retain(|s| s.points.iter().any(|p| p.y < 0.68));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [FontKind; 6] = [
        FontKind::AtelierBlock,
        FontKind::BelfastSerif,
        FontKind::TambourScript,
        FontKind::CrestMonogram,
        FontKind::MicroRun,
        FontKind::SashikoGeo,
    ];

    #[test]
    fn accented_letters_keep_the_plain_letter_and_add_a_mark() {
        for kind in KINDS {
            for (accented, plain) in [
                ('é', 'e'),
                ('Ó', 'O'),
                ('ñ', 'n'),
                ('ç', 'c'),
                ('ł', 'l'),
                ('ü', 'u'),
            ] {
                let base = base_glyph(kind, plain);
                let got = composed_glyph(kind, accented).expect("composed");
                assert_eq!(got.advance, base.advance, "{accented} {kind:?}");
                assert!(
                    got.strokes.len() > base.strokes.len(),
                    "{accented} {kind:?}"
                );
            }
        }
    }

    #[test]
    fn accented_i_swaps_its_dot_for_the_mark() {
        for kind in KINDS {
            if kind == FontKind::CrestMonogram {
                continue; // capitals only: no dot to replace
            }
            let dotted = base_glyph(kind, 'i');
            let acute = composed_glyph(kind, 'í').expect("composed");
            assert_eq!(acute.strokes.len(), dotted.strokes.len(), "{kind:?}");
        }
    }

    #[test]
    fn plain_letters_are_left_to_the_font() {
        for ch in ['a', 'Z', '7', '\'', '-'] {
            assert!(composed_glyph(FontKind::AtelierBlock, ch).is_none());
        }
        assert!(composed_glyph(FontKind::AtelierBlock, '’').is_some());
    }
}
