//! Printable PDF 1.4 Operator Production Run Sheet generator.
//!
//! Produces a 100% spec-compliant binary PDF 1.4 document with:
//! - Exact byte-offset `xref` table, `trailer`, `startxref`, and `%%EOF`.
//! - Built-in Type1 Helvetica, Helvetica-Bold, Courier, and Courier-Bold fonts.
//! - Embedded photorealistic 3D stitched preview Image XObject (`/FlateDecode` with PNG Predictor 15).
//! - Atelier header, millimeter + inch dimension callouts, 8-card production metrics grid,
//!   color-stop sequence table with real RGB color swatch rectangles (multi-page capable),
//!   density & machine safety diagnostics box, and `ALGD LTD · tambourstitch.com` footer.

use std::fmt::Write as _;

use tambour_model::{CompiledPlan, TambourError, TambourResult, WarningSeverity};

use crate::common::{sanitize_ascii_label, split_plan_into_color_blocks};
use crate::render_png::render_preview_rgb_raw;

const PAGE_W: f64 = 595.28; // A4 width in points
const PAGE_H: f64 = 841.89; // A4 height in points
const MARGIN: f64 = 38.0;

// Atelier identity colors normalized to 0..1 RGB.
const COL_PAPER: (f64, f64, f64) = (0.984, 0.973, 0.945); // #FBF8F1
const COL_LINEN: (f64, f64, f64) = (0.961, 0.941, 0.902); // #F5F0E6
const COL_INK: (f64, f64, f64) = (0.106, 0.118, 0.137); // #1B1E23
const COL_MUTED: (f64, f64, f64) = (0.333, 0.310, 0.271); // #554F45
const COL_BRASS: (f64, f64, f64) = (0.651, 0.431, 0.133); // #A66E22
const COL_SEAM: (f64, f64, f64) = (0.847, 0.812, 0.753); // #D8CFC0
const COL_SAGE: (f64, f64, f64) = (0.180, 0.435, 0.306); // #2E6F4E
const COL_SAGE_BG: (f64, f64, f64) = (0.922, 0.957, 0.933);
const COL_CRIMSON: (f64, f64, f64) = (0.690, 0.196, 0.153); // #B03227
const COL_WARN_BG: (f64, f64, f64) = (0.988, 0.937, 0.925);

/// Sanitize and escape a string for PDF Type1 WinAnsi/ASCII literal syntax `(...)`.
fn pdf_escape(s: &str, max_chars: usize) -> String {
    let clean = sanitize_ascii_label(s, max_chars);
    let mut out = String::with_capacity(clean.len() + 4);
    for ch in clean.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

/// Format an integer with comma thousands separators (e.g. `12480` -> `"12,480"`).
fn format_thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Format estimated stitch minutes into `"Xm Ys"`.
fn format_duration(minutes: f64) -> String {
    let total_secs = (minutes.max(0.0) * 60.0).round() as u64;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    if mins == 0 {
        format!("{secs} sec")
    } else {
        format!("{mins} min {secs:02} sec")
    }
}

/// Compress an RGB8 image into a PNG-filtered zlib (`IDAT`) stream suitable for PDF
/// `/Filter /FlateDecode` with `/DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns W >>`.
fn encode_pdf_png_idat(w: u32, h: u32, rgb: &[u8]) -> TambourResult<Vec<u8>> {
    let mut png_bytes = Vec::with_capacity(rgb.len() / 2);
    {
        let mut enc = png::Encoder::new(&mut png_bytes, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_filter(png::FilterType::Sub);
        let mut writer = enc.write_header().map_err(|e| TambourError::Format {
            format: "pdf".into(),
            message: format!("Failed to encode PDF preview image: {e}"),
        })?;
        writer
            .write_image_data(rgb)
            .map_err(|e| TambourError::Format {
                format: "pdf".into(),
                message: format!("Failed to compress PDF preview image: {e}"),
            })?;
    }

    // Extract concatenated IDAT chunk payloads from the PNG buffer.
    if png_bytes.len() < 8 || &png_bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return Err(TambourError::Format {
            format: "pdf".into(),
            message: "Internal PNG encoding produced invalid signature".into(),
        });
    }
    let mut idat = Vec::with_capacity(png_bytes.len());
    let mut pos = 8usize;
    while pos + 12 <= png_bytes.len() {
        let len = u32::from_be_bytes([
            png_bytes[pos],
            png_bytes[pos + 1],
            png_bytes[pos + 2],
            png_bytes[pos + 3],
        ]) as usize;
        let chunk_type = &png_bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let Some(data_end) = data_start.checked_add(len) else {
            break;
        };
        let Some(next_pos) = data_end.checked_add(4) else {
            break;
        };
        if next_pos > png_bytes.len() {
            break;
        }
        if chunk_type == b"IDAT" {
            idat.extend_from_slice(&png_bytes[data_start..data_end]);
        }
        pos = next_pos;
    }

    if idat.is_empty() {
        return Err(TambourError::Format {
            format: "pdf".into(),
            message: "No IDAT stream found in preview PNG".into(),
        });
    }
    Ok(idat)
}

/// Low-level PDF page content-stream builder.
struct PageCanvas {
    ops: String,
}

impl PageCanvas {
    fn new() -> Self {
        Self {
            ops: String::with_capacity(8192),
        }
    }

    fn set_fill(&mut self, c: (f64, f64, f64)) {
        let _ = writeln!(self.ops, "{:.3} {:.3} {:.3} rg", c.0, c.1, c.2);
    }

    fn set_stroke(&mut self, c: (f64, f64, f64)) {
        let _ = writeln!(self.ops, "{:.3} {:.3} {:.3} RG", c.0, c.1, c.2);
    }

    fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64, c: (f64, f64, f64)) {
        self.set_fill(c);
        let _ = writeln!(self.ops, "{x:.2} {y:.2} {w:.2} {h:.2} re f");
    }

    fn stroke_rect(&mut self, x: f64, y: f64, w: f64, h: f64, lw: f64, c: (f64, f64, f64)) {
        self.set_stroke(c);
        let _ = writeln!(
            self.ops,
            "{lw:.2} w [] 0 d {x:.2} {y:.2} {w:.2} {h:.2} re S"
        );
    }

    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, lw: f64, c: (f64, f64, f64)) {
        self.set_stroke(c);
        let _ = writeln!(
            self.ops,
            "{lw:.2} w [] 0 d {x0:.2} {y0:.2} m {x1:.2} {y1:.2} l S"
        );
    }

    /// Signature Tambour running-stitch dashed seam rule!
    fn dashed_seam(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: (f64, f64, f64)) {
        self.set_stroke(c);
        let _ = writeln!(
            self.ops,
            "0.75 w [3.2 2.2] 0 d {x0:.2} {y0:.2} m {x1:.2} {y1:.2} l S [] 0 d"
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        font: &str,
        size: f64,
        x: f64,
        y: f64,
        c: (f64, f64, f64),
        s: &str,
        max_chars: usize,
    ) {
        let esc = pdf_escape(s, max_chars);
        self.set_fill(c);
        let _ = writeln!(
            self.ops,
            "BT /{font} {size:.1} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({esc}) Tj ET"
        );
    }

    /// Right-aligned monospace text (Courier glyph width = 0.60 × font_size).
    #[allow(clippy::too_many_arguments)]
    fn text_right_mono(
        &mut self,
        font: &str,
        size: f64,
        right_x: f64,
        y: f64,
        c: (f64, f64, f64),
        s: &str,
        max_chars: usize,
    ) {
        let clean = sanitize_ascii_label(s, max_chars);
        let width_pt = clean.len() as f64 * size * 0.60;
        self.text(font, size, right_x - width_pt, y, c, &clean, max_chars);
    }

    fn draw_image(&mut self, name: &str, x: f64, y: f64, w: f64, h: f64) {
        let _ = writeln!(
            self.ops,
            "q {w:.2} 0 0 {h:.2} {x:.2} {y:.2} cm /{name} Do Q"
        );
    }
}

/// Minimal, exact PDF 1.4 binary writer with automatic byte-offset `xref` construction.
struct PdfWriter {
    buf: Vec<u8>,
    offsets: Vec<usize>,
}

impl PdfWriter {
    fn new() -> Self {
        let mut buf = Vec::with_capacity(65_536);
        buf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        Self {
            buf,
            offsets: Vec::new(),
        }
    }

    fn alloc_id(&mut self) -> usize {
        self.offsets.push(0);
        self.offsets.len()
    }

    fn write_object(&mut self, id: usize, body: &[u8]) {
        self.offsets[id - 1] = self.buf.len();
        let header = format!("{id} 0 obj\n");
        self.buf.extend_from_slice(header.as_bytes());
        self.buf.extend_from_slice(body);
        if !body.ends_with(b"\n") {
            self.buf.push(b'\n');
        }
        self.buf.extend_from_slice(b"endobj\n");
    }

    fn write_stream_object(&mut self, id: usize, dict_entries: &str, stream_data: &[u8]) {
        self.offsets[id - 1] = self.buf.len();
        let header = format!(
            "{id} 0 obj\n<< {dict_entries} /Length {} >>\nstream\n",
            stream_data.len()
        );
        self.buf.extend_from_slice(header.as_bytes());
        self.buf.extend_from_slice(stream_data);
        self.buf.extend_from_slice(b"\nendstream\nendobj\n");
    }

    fn finish(mut self, catalog_id: usize) -> Vec<u8> {
        let xref_offset = self.buf.len();
        let obj_count = self.offsets.len() + 1;
        let mut xref = format!("xref\n0 {obj_count}\n0000000000 65535 f \n");
        for &off in &self.offsets {
            let _ = writeln!(xref, "{off:010} 00000 n ");
        }
        let _ = write!(
            xref,
            "trailer\n<< /Size {obj_count} /Root {catalog_id} 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
        );
        self.buf.extend_from_slice(xref.as_bytes());
        self.buf
    }
}

struct StopRow {
    stop_num: usize,
    r: u8,
    g: u8,
    b: u8,
    brand_code: String,
    name: String,
    stitches: usize,
    trims: usize,
    thread_m: f64,
}

fn collect_stop_rows(plan: &CompiledPlan) -> Vec<StopRow> {
    if !plan.color_stops.is_empty() {
        return plan
            .color_stops
            .iter()
            .enumerate()
            .map(|(i, s)| StopRow {
                stop_num: i + 1,
                r: s.thread.r,
                g: s.thread.g,
                b: s.thread.b,
                brand_code: format!("{} {}", s.thread.brand.display_name(), s.thread.code),
                name: s.thread.name.clone(),
                stitches: s.stitch_count,
                trims: s.trim_count,
                thread_m: s.thread_length_m,
            })
            .collect();
    }

    split_plan_into_color_blocks(plan)
        .into_iter()
        .enumerate()
        .map(|(i, b)| {
            let stitches = b
                .stitches
                .iter()
                .filter(|s| matches!(s.op, tambour_model::StitchOp::Normal))
                .count();
            let trims = b
                .stitches
                .iter()
                .filter(|s| matches!(s.op, tambour_model::StitchOp::Trim))
                .count();
            StopRow {
                stop_num: i + 1,
                r: b.thread.r,
                g: b.thread.g,
                b: b.thread.b,
                brand_code: format!("{} {}", b.thread.brand.display_name(), b.thread.code),
                name: b.thread.name,
                stitches,
                trims,
                thread_m: (stitches as f64 * 0.0055),
            }
        })
        .collect()
}

fn draw_page_footer(c: &mut PageCanvas, page_num: usize, total_pages: usize) {
    let y_rule = 36.0;
    c.dashed_seam(MARGIN, y_rule, PAGE_W - MARGIN, y_rule, COL_SEAM);
    c.text(
        "F3",
        8.0,
        MARGIN,
        22.0,
        COL_MUTED,
        "ALGD LTD - tambourstitch.com",
        64,
    );
    let right_label = format!("Page {page_num} of {total_pages} - Operator Production Copy");
    c.text_right_mono(
        "F3",
        8.0,
        PAGE_W - MARGIN,
        22.0,
        COL_MUTED,
        &right_label,
        64,
    );
}

fn draw_stop_table_header(c: &mut PageCanvas, y: f64) {
    c.fill_rect(MARGIN, y - 4.0, PAGE_W - 2.0 * MARGIN, 18.0, COL_INK);
    let ty = y + 2.0;
    c.text("F4", 7.5, MARGIN + 6.0, ty, COL_PAPER, "STOP", 8);
    c.text("F4", 7.5, MARGIN + 40.0, ty, COL_PAPER, "SWATCH", 8);
    c.text("F4", 7.5, MARGIN + 86.0, ty, COL_PAPER, "BRAND & CODE", 20);
    c.text("F4", 7.5, MARGIN + 244.0, ty, COL_PAPER, "THREAD NAME", 20);
    c.text_right_mono("F4", 7.5, MARGIN + 412.0, ty, COL_PAPER, "STITCHES", 10);
    c.text_right_mono("F4", 7.5, MARGIN + 458.0, ty, COL_PAPER, "TRIMS", 8);
    c.text_right_mono(
        "F4",
        7.5,
        PAGE_W - MARGIN - 6.0,
        ty,
        COL_PAPER,
        "THREAD",
        10,
    );
}

fn draw_stop_row(c: &mut PageCanvas, row: &StopRow, y: f64, shaded: bool) {
    let row_h = 17.5;
    if shaded {
        c.fill_rect(MARGIN, y - 4.5, PAGE_W - 2.0 * MARGIN, row_h, COL_LINEN);
    }
    let ty = y + 1.0;

    // Stop index
    c.text(
        "F4",
        8.5,
        MARGIN + 8.0,
        ty,
        COL_BRASS,
        &format!("{:02}", row.stop_num),
        4,
    );

    // Real RGB color swatch rectangle with crisp outline.
    let sw_x = MARGIN + 42.0;
    let sw_y = y - 2.0;
    let sw_col = (
        f64::from(row.r) / 255.0,
        f64::from(row.g) / 255.0,
        f64::from(row.b) / 255.0,
    );
    c.fill_rect(sw_x, sw_y, 28.0, 11.5, sw_col);
    c.stroke_rect(sw_x, sw_y, 28.0, 11.5, 0.5, COL_INK);

    // Brand & catalog code
    c.text("F1", 8.5, MARGIN + 86.0, ty, COL_INK, &row.brand_code, 30);

    // Thread name
    c.text("F2", 8.5, MARGIN + 244.0, ty, COL_INK, &row.name, 26);

    // Stitch count
    c.text_right_mono(
        "F3",
        8.5,
        MARGIN + 412.0,
        ty,
        COL_INK,
        &format_thousands(row.stitches),
        12,
    );

    // Trims
    c.text_right_mono(
        "F3",
        8.5,
        MARGIN + 458.0,
        ty,
        COL_MUTED,
        &row.trims.to_string(),
        8,
    );

    // Thread length (m)
    c.text_right_mono(
        "F3",
        8.5,
        PAGE_W - MARGIN - 6.0,
        ty,
        COL_INK,
        &format!("{:.2} m", row.thread_m),
        10,
    );

    c.line(MARGIN, y - 4.5, PAGE_W - MARGIN, y - 4.5, 0.35, COL_SEAM);
}

/// Generate a complete, spec-compliant binary PDF 1.4 Operator Production Run Sheet.
pub fn render_operator_pdf(plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
    // 1. Render photorealistic 3D stitched preview and compress into PNG-predictor zlib stream.
    let img_dim = 480u32;
    let (img_w, img_h, rgb) = render_preview_rgb_raw(plan, img_dim, img_dim);
    let idat_stream = encode_pdf_png_idat(img_w, img_h, &rgb)?;

    let stop_rows = collect_stop_rows(plan);
    let preset = plan.fabric.preset();

    // Determine page count: page 1 holds up to 11 stop rows below preview + metrics + diagnostics;
    // overflow pages hold up to 36 stop rows each.
    let page1_max_rows = 11usize;
    let overflow_rows = stop_rows.len().saturating_sub(page1_max_rows);
    let extra_pages = if overflow_rows == 0 {
        0
    } else {
        overflow_rows.div_ceil(36)
    };
    let total_pages = 1 + extra_pages;

    let mut page_streams: Vec<String> = Vec::with_capacity(total_pages);

    // -----------------------------------------------------------------------
    // Page 1: Header + Hero Stitched Preview + Metrics Grid + Stop Table + Diagnostics
    // -----------------------------------------------------------------------
    let mut p1 = PageCanvas::new();
    let content_w = PAGE_W - 2.0 * MARGIN;

    // Warm atelier paper background
    p1.fill_rect(0.0, 0.0, PAGE_W, PAGE_H, COL_PAPER);

    // Top brass accent rule
    p1.fill_rect(MARGIN, PAGE_H - 30.0, content_w, 2.5, COL_BRASS);

    // Atelier header band
    p1.text(
        "F4",
        8.5,
        MARGIN,
        PAGE_H - 46.0,
        COL_BRASS,
        "TAMBOUR PRODUCTION RUN SHEET",
        48,
    );
    p1.text_right_mono(
        "F3",
        8.0,
        PAGE_W - MARGIN,
        PAGE_H - 46.0,
        COL_MUTED,
        &format!("HOOP: {}", plan.hoop.name),
        40,
    );
    p1.text("F2", 19.0, MARGIN, PAGE_H - 68.0, COL_INK, &plan.title, 46);
    p1.text_right_mono(
        "F3",
        8.0,
        PAGE_W - MARGIN,
        PAGE_H - 64.0,
        COL_MUTED,
        &format!("FABRIC: {}", preset.name),
        36,
    );
    p1.dashed_seam(
        MARGIN,
        PAGE_H - 78.0,
        PAGE_W - MARGIN,
        PAGE_H - 78.0,
        COL_BRASS,
    );

    // Centered stitched 3D preview image inside architectural bordered frame with dimension callouts.
    let preview_size = 218.0;
    let preview_x = (PAGE_W - preview_size) * 0.5;
    let preview_y = PAGE_H - 320.0;

    // Frame shadow & border
    p1.fill_rect(
        preview_x + 3.0,
        preview_y - 3.0,
        preview_size,
        preview_size,
        COL_SEAM,
    );
    p1.draw_image("Im1", preview_x, preview_y, preview_size, preview_size);
    p1.stroke_rect(
        preview_x,
        preview_y,
        preview_size,
        preview_size,
        0.9,
        COL_INK,
    );

    // Top horizontal dimension bar
    let w_mm = plan.metrics.width_mm;
    let h_mm = plan.metrics.height_mm;
    let w_in = w_mm / 25.4;
    let h_in = h_mm / 25.4;
    let dim_top_y = preview_y + preview_size + 11.0;
    p1.line(
        preview_x,
        dim_top_y,
        preview_x + preview_size,
        dim_top_y,
        0.5,
        COL_BRASS,
    );
    p1.line(
        preview_x,
        dim_top_y - 3.0,
        preview_x,
        dim_top_y + 3.0,
        0.5,
        COL_BRASS,
    );
    p1.line(
        preview_x + preview_size,
        dim_top_y - 3.0,
        preview_x + preview_size,
        dim_top_y + 3.0,
        0.5,
        COL_BRASS,
    );
    let w_label = format!("{w_mm:.1} mm ({w_in:.2} in)");
    let w_pill_w = (w_label.len() as f64 * 4.8) + 12.0;
    p1.fill_rect(
        PAGE_W * 0.5 - w_pill_w * 0.5,
        dim_top_y - 4.5,
        w_pill_w,
        10.0,
        COL_PAPER,
    );
    p1.text(
        "F4",
        7.8,
        PAGE_W * 0.5 - (w_label.len() as f64 * 2.34),
        dim_top_y - 2.2,
        COL_INK,
        &w_label,
        32,
    );

    // Right vertical dimension bar
    let dim_right_x = preview_x + preview_size + 12.0;
    p1.line(
        dim_right_x,
        preview_y,
        dim_right_x,
        preview_y + preview_size,
        0.5,
        COL_BRASS,
    );
    p1.line(
        dim_right_x - 3.0,
        preview_y,
        dim_right_x + 3.0,
        preview_y,
        0.5,
        COL_BRASS,
    );
    p1.line(
        dim_right_x - 3.0,
        preview_y + preview_size,
        dim_right_x + 3.0,
        preview_y + preview_size,
        0.5,
        COL_BRASS,
    );
    p1.text(
        "F4",
        7.8,
        dim_right_x + 6.0,
        preview_y + preview_size * 0.5 + 3.0,
        COL_INK,
        &format!("{h_mm:.1} mm"),
        16,
    );
    p1.text(
        "F3",
        7.2,
        dim_right_x + 6.0,
        preview_y + preview_size * 0.5 - 7.0,
        COL_MUTED,
        &format!("({h_in:.2} in)"),
        16,
    );

    // Production Metrics Grid (2 rows × 4 cards)
    let grid_top = preview_y - 16.0;
    let card_gap = 7.0;
    let card_w = (content_w - 3.0 * card_gap) / 4.0;
    let card_h = 40.0;

    let cards: [(&str, String, String); 8] = [
        (
            "TOTAL STITCHES",
            format_thousands(plan.metrics.total_stitches),
            format!("Max {:.1} pen/mm2", plan.metrics.max_density_per_mm2),
        ),
        (
            "DIMENSIONS",
            format!("{w_mm:.1} x {h_mm:.1} mm"),
            format!("{w_in:.2} x {h_in:.2} inches"),
        ),
        (
            "RECOMMENDED HOOP",
            plan.hoop.name.clone(),
            plan.hoop.brand.clone(),
        ),
        (
            "EST. RUN TIME",
            format_duration(plan.metrics.estimated_minutes_800spm),
            "At 800 SPM + trims/stops".into(),
        ),
        (
            "COLOR STOPS",
            format!("{} stops", stop_rows.len()),
            format!("{} color changes", plan.metrics.color_changes),
        ),
        (
            "TRIMS & JUMPS",
            format!(
                "{} trims / {} jumps",
                plan.metrics.trim_count, plan.metrics.jump_count
            ),
            "Auto-trim machine path".into(),
        ),
        (
            "THREAD REQUIRED",
            format!("{:.2} m", plan.metrics.total_thread_m),
            "Top + lock tension est.".into(),
        ),
        (
            "FABRIC & STABILIZER",
            preset.name.clone(),
            format!("Pull comp {:.2} mm", preset.recommended_pull_comp_mm),
        ),
    ];

    for (idx, (label, val, sub)) in cards.iter().enumerate() {
        let row = idx / 4;
        let col = idx % 4;
        let cx = MARGIN + col as f64 * (card_w + card_gap);
        let cy = grid_top - (row as f64 + 1.0) * card_h - row as f64 * card_gap;
        p1.fill_rect(cx, cy, card_w, card_h, COL_LINEN);
        p1.stroke_rect(cx, cy, card_w, card_h, 0.5, COL_SEAM);
        p1.text(
            "F4",
            6.5,
            cx + 6.0,
            cy + card_h - 10.5,
            COL_BRASS,
            label,
            24,
        );
        p1.text("F2", 9.5, cx + 6.0, cy + card_h - 23.0, COL_INK, val, 22);
        p1.text("F1", 6.8, cx + 6.0, cy + 6.5, COL_MUTED, sub, 28);
    }

    // Color-Stop Sequence Table
    let table_title_y = grid_top - 2.0 * card_h - card_gap - 20.0;
    p1.text(
        "F4",
        8.5,
        MARGIN,
        table_title_y,
        COL_BRASS,
        "COLOR-STOP SEQUENCE",
        32,
    );
    if total_pages > 1 {
        p1.text_right_mono(
            "F3",
            7.5,
            PAGE_W - MARGIN,
            table_title_y,
            COL_MUTED,
            &format!(
                "Showing 1-{} of {} (continued on Page 2)",
                page1_max_rows.min(stop_rows.len()),
                stop_rows.len()
            ),
            52,
        );
    }
    let header_y = table_title_y - 18.0;
    draw_stop_table_header(&mut p1, header_y);

    let mut cur_y = header_y - 18.0;
    for (i, row) in stop_rows.iter().take(page1_max_rows).enumerate() {
        draw_stop_row(&mut p1, row, cur_y, i % 2 == 1);
        cur_y -= 17.5;
    }

    // Density & Safety Diagnostics Box (anchored neatly above footer)
    let diag_h = 46.0;
    let diag_y = 48.0;
    let is_clear = plan.hotspots.is_empty()
        && !plan.metrics.exceeds_hoop
        && !plan.warnings.iter().any(|w| {
            matches!(
                w.severity,
                WarningSeverity::Danger | WarningSeverity::Caution
            )
        });

    if is_clear {
        p1.fill_rect(MARGIN, diag_y, content_w, diag_h, COL_SAGE_BG);
        p1.stroke_rect(MARGIN, diag_y, content_w, diag_h, 0.75, COL_SAGE);
        p1.fill_rect(MARGIN, diag_y, 4.0, diag_h, COL_SAGE);
        p1.text(
            "F2",
            9.5,
            MARGIN + 12.0,
            diag_y + diag_h - 15.0,
            COL_SAGE,
            "DENSITY & SAFETY CHECK: CLEAR - READY FOR MACHINE",
            64,
        );
        p1.text(
            "F1",
            8.0,
            MARGIN + 12.0,
            diag_y + 18.0,
            COL_INK,
            &format!(
                "Peak density {:.1} penetrations/mm2. Fits within {} hoop cleanly.",
                plan.metrics.max_density_per_mm2, plan.hoop.name
            ),
            110,
        );
        p1.text(
            "F3",
            7.2,
            MARGIN + 12.0,
            diag_y + 7.0,
            COL_MUTED,
            &format!("Stabilizer: {}", preset.stabilizer_note),
            112,
        );
    } else {
        p1.fill_rect(MARGIN, diag_y, content_w, diag_h, COL_WARN_BG);
        p1.stroke_rect(MARGIN, diag_y, content_w, diag_h, 0.75, COL_CRIMSON);
        p1.fill_rect(MARGIN, diag_y, 4.0, diag_h, COL_CRIMSON);
        p1.text(
            "F2",
            9.5,
            MARGIN + 12.0,
            diag_y + diag_h - 15.0,
            COL_CRIMSON,
            &format!(
                "DENSITY & SAFETY DIAGNOSTICS: {} WARNING(S), {} HOTSPOT(S)",
                plan.warnings.len(),
                plan.hotspots.len()
            ),
            72,
        );
        let summary_line = plan
            .warnings
            .first()
            .map(|w| w.message.clone())
            .unwrap_or_else(|| {
                format!(
                    "Peak needle density {:.1} penetrations/mm2 detected. Inspect dense zones before stitching.",
                    plan.metrics.max_density_per_mm2
                )
            });
        p1.text(
            "F1",
            8.0,
            MARGIN + 12.0,
            diag_y + 16.0,
            COL_INK,
            &summary_line,
            102,
        );
        if let Some(second) = plan.warnings.get(1) {
            p1.text(
                "F1",
                7.5,
                MARGIN + 12.0,
                diag_y + 6.0,
                COL_MUTED,
                &second.message,
                104,
            );
        } else {
            p1.text(
                "F3",
                7.2,
                MARGIN + 12.0,
                diag_y + 6.0,
                COL_MUTED,
                &format!("Stabilizer note: {}", preset.stabilizer_note),
                104,
            );
        }
    }

    draw_page_footer(&mut p1, 1, total_pages);
    page_streams.push(p1.ops);

    // -----------------------------------------------------------------------
    // Overflow pages for designs with >11 color stops
    // -----------------------------------------------------------------------
    for page_idx in 0..extra_pages {
        let mut pc = PageCanvas::new();
        pc.fill_rect(0.0, 0.0, PAGE_W, PAGE_H, COL_PAPER);
        pc.fill_rect(MARGIN, PAGE_H - 30.0, content_w, 2.5, COL_BRASS);
        pc.text(
            "F4",
            8.5,
            MARGIN,
            PAGE_H - 46.0,
            COL_BRASS,
            "TAMBOUR PRODUCTION RUN SHEET - COLOR-STOP CONTINUATION",
            64,
        );
        pc.text("F2", 14.0, MARGIN, PAGE_H - 64.0, COL_INK, &plan.title, 54);
        pc.dashed_seam(
            MARGIN,
            PAGE_H - 74.0,
            PAGE_W - MARGIN,
            PAGE_H - 74.0,
            COL_BRASS,
        );

        let header_y = PAGE_H - 96.0;
        draw_stop_table_header(&mut pc, header_y);
        let mut cy = header_y - 18.0;

        let start = page1_max_rows + page_idx * 36;
        let end = (start + 36).min(stop_rows.len());
        for (i, row) in stop_rows[start..end].iter().enumerate() {
            draw_stop_row(&mut pc, row, cy, i % 2 == 1);
            cy -= 17.5;
        }

        draw_page_footer(&mut pc, page_idx + 2, total_pages);
        page_streams.push(pc.ops);
    }

    // -----------------------------------------------------------------------
    // Assemble PDF 1.4 Indirect Objects
    // -----------------------------------------------------------------------
    let mut pdf = PdfWriter::new();

    let catalog_id = pdf.alloc_id();
    let pages_id = pdf.alloc_id();
    let f1_id = pdf.alloc_id();
    let f2_id = pdf.alloc_id();
    let f3_id = pdf.alloc_id();
    let f4_id = pdf.alloc_id();
    let img_id = pdf.alloc_id();

    let mut page_ids = Vec::with_capacity(page_streams.len());
    let mut content_ids = Vec::with_capacity(page_streams.len());
    for _ in 0..page_streams.len() {
        page_ids.push(pdf.alloc_id());
        content_ids.push(pdf.alloc_id());
    }

    // 1. Catalog
    pdf.write_object(
        catalog_id,
        format!("<< /Type /Catalog /Pages {pages_id} 0 R >>").as_bytes(),
    );

    // 2. Pages tree
    let kids_str: String = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    pdf.write_object(
        pages_id,
        format!(
            "<< /Type /Pages /Kids [ {kids_str} ] /Count {} >>",
            page_ids.len()
        )
        .as_bytes(),
    );

    // 3–6. Base-14 Type1 Fonts
    pdf.write_object(
        f1_id,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    );
    pdf.write_object(
        f2_id,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
    );
    pdf.write_object(
        f3_id,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>",
    );
    pdf.write_object(
        f4_id,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold /Encoding /WinAnsiEncoding >>",
    );

    // 7. Embedded 3D Thread Preview Image XObject (/FlateDecode + PNG Predictor 15)
    let img_dict = format!(
        "/Type /XObject /Subtype /Image /Width {img_w} /Height {img_h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns {img_w} >>"
    );
    pdf.write_stream_object(img_id, &img_dict, &idat_stream);

    // 8.. Page & Content objects
    let resources = format!(
        "<< /Font << /F1 {f1_id} 0 R /F2 {f2_id} 0 R /F3 {f3_id} 0 R /F4 {f4_id} 0 R >> /XObject << /Im1 {img_id} 0 R >> >>"
    );
    for (idx, stream_text) in page_streams.iter().enumerate() {
        let pid = page_ids[idx];
        let cid = content_ids[idx];
        pdf.write_object(
            pid,
            format!(
                "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {PAGE_W:.2} {PAGE_H:.2}] /Resources {resources} /Contents {cid} 0 R >>"
            )
            .as_bytes(),
        );
        pdf.write_stream_object(cid, "", stream_text.as_bytes());
    }

    Ok(pdf.finish(catalog_id))
}
