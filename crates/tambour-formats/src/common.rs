//! Shared binary codec primitives, coordinate utilities, and `CompiledPlan` reconstruction.

use tambour_model::{
    BBox, ColorStopSummary, CompiledPlan, CompiledStitch, DensityGrid, DensityHotspot,
    DiagnosticWarning, FREE_TIER_MAX_HOOP_MM, FREE_TIER_MAX_STITCHES, FabricType, HoopSpec, Point,
    StitchMetrics, StitchOp, TambourError, TambourResult, ThreadColor, WarningSeverity,
};

/// Hard upper bound on decoded stitches to prevent memory exhaustion on adversarial inputs.
pub const MAX_DECODED_STITCHES: usize = 1_000_000;

/// Hard upper bound on decoded color stops.
pub const MAX_COLOR_STOPS: usize = 512;

/// Construct a `TambourError::Format`.
#[inline]
pub fn format_err(format: &str, message: impl Into<String>) -> TambourError {
    TambourError::Format {
        format: format.to_string(),
        message: message.into(),
    }
}

/// Safe, bounds-checked, zero-panic binary reader cursor.
#[derive(Debug, Clone)]
pub struct ByteReader<'a> {
    data: &'a [u8],
    pos: usize,
    format: &'static str,
}

impl<'a> ByteReader<'a> {
    pub const fn new(data: &'a [u8], format: &'static str) -> Self {
        Self {
            data,
            pos: 0,
            format,
        }
    }

    #[inline]
    pub const fn pos(&self) -> usize {
        self.pos
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.data.len()
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    #[inline]
    pub const fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    #[inline]
    pub fn seek(&mut self, offset: usize) -> TambourResult<()> {
        if offset > self.data.len() {
            return Err(format_err(
                self.format,
                format!(
                    "Seek offset {offset} exceeds file length {}",
                    self.data.len()
                ),
            ));
        }
        self.pos = offset;
        Ok(())
    }

    #[inline]
    pub fn skip(&mut self, count: usize) -> TambourResult<()> {
        let next = self
            .pos
            .checked_add(count)
            .ok_or_else(|| format_err(self.format, "Offset overflow while skipping bytes"))?;
        self.seek(next)
    }

    #[inline]
    pub fn peek_u8(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    #[inline]
    pub fn peek_slice(&self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        self.data.get(self.pos..end)
    }

    #[inline]
    pub fn read_u8(&mut self) -> TambourResult<u8> {
        let b = *self
            .data
            .get(self.pos)
            .ok_or_else(|| format_err(self.format, "Unexpected EOF reading u8"))?;
        self.pos += 1;
        Ok(b)
    }

    #[inline]
    pub fn read_i8(&mut self) -> TambourResult<i8> {
        Ok(self.read_u8()? as i8)
    }

    #[inline]
    pub fn read_bytes(&mut self, n: usize) -> TambourResult<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| format_err(self.format, "Byte slice length overflow"))?;
        let slice = self.data.get(self.pos..end).ok_or_else(|| {
            format_err(
                self.format,
                format!("Unexpected EOF reading {n} bytes at offset {}", self.pos),
            )
        })?;
        self.pos = end;
        Ok(slice)
    }

    #[inline]
    pub fn read_u16_le(&mut self) -> TambourResult<u16> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    #[inline]
    pub fn read_u16_be(&mut self) -> TambourResult<u16> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    #[inline]
    pub fn read_i16_be(&mut self) -> TambourResult<i16> {
        let b = self.read_bytes(2)?;
        Ok(i16::from_be_bytes([b[0], b[1]]))
    }

    #[inline]
    pub fn read_u24_le(&mut self) -> TambourResult<u32> {
        let b = self.read_bytes(3)?;
        Ok(u32::from(b[0]) | (u32::from(b[1]) << 8) | (u32::from(b[2]) << 16))
    }

    #[inline]
    pub fn read_u32_le(&mut self) -> TambourResult<u32> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    pub fn read_i32_le(&mut self) -> TambourResult<i32> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    pub fn read_u32_be(&mut self) -> TambourResult<u32> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    pub fn read_i32_be(&mut self) -> TambourResult<i32> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Read a length-prefixed UTF-16BE string (byte length in `u16 BE`), returning sanitized UTF-8.
    pub fn read_utf16be_string(&mut self) -> TambourResult<String> {
        let byte_len = usize::from(self.read_u16_be()?);
        let raw = self.read_bytes(byte_len)?;
        let mut units = Vec::with_capacity(byte_len / 2);
        for chunk in raw.as_chunks::<2>().0 {
            units.push(u16::from_be_bytes(*chunk));
        }
        Ok(String::from_utf16_lossy(&units)
            .trim_matches('\0')
            .trim()
            .to_string())
    }

    /// Read a length-prefixed ASCII/Latin-1 string (`u16 BE` byte length).
    pub fn read_u16be_ascii(&mut self) -> TambourResult<String> {
        let byte_len = usize::from(self.read_u16_be()?);
        let raw = self.read_bytes(byte_len)?;
        Ok(latin1_trimmed(raw))
    }
}

/// Convert raw Latin-1 / ASCII bytes into a clean trimmed String, stripping NULs and control chars.
pub fn latin1_trimmed(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b == 0 {
            break;
        }
        if b >= 0x20 && b != 0x7F {
            out.push(b as char);
        }
    }
    out.trim().to_string()
}

/// Sanitize a design title into printable ASCII truncated to `max_len`.
pub fn sanitize_ascii_label(title: &str, max_len: usize) -> String {
    let mut out = String::with_capacity(max_len);
    for ch in title.chars() {
        if out.len() >= max_len {
            break;
        }
        if ch.is_ascii() && !ch.is_ascii_control() {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push(' ');
        } else {
            out.push(transliterate_char(ch));
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        "TAMBOUR".chars().take(max_len).collect()
    } else {
        trimmed.to_string()
    }
}

/// Transliterate common accented Latin/punctuation characters to clean ASCII for legacy formats & Type1 PDF fonts.
pub fn transliterate_char(ch: char) -> char {
    match ch {
        'À'..='Å' => 'A',
        'à'..='å' => 'a',
        'Ç' => 'C',
        'ç' => 'c',
        'È'..='Ë' => 'E',
        'è'..='ë' => 'e',
        'Ì'..='Ï' => 'I',
        'ì'..='ï' => 'i',
        'Ñ' => 'N',
        'ñ' => 'n',
        'Ò'..='Ö' | 'Ø' => 'O',
        'ò'..='ö' | 'ø' => 'o',
        'Ù'..='Ü' => 'U',
        'ù'..='ü' => 'u',
        'Ý' | 'Ÿ' => 'Y',
        'ý' | 'ÿ' => 'y',
        '×' => 'x',
        '·' | '•' => '-',
        '—' | '–' => '-',
        '‘' | '’' => '\'',
        '“' | '”' => '"',
        '£' => 'L',
        _ => ' ',
    }
}

/// Convert millimeters to integer 0.1 mm units safely (clamped to prevent overflow).
#[inline]
pub fn mm_to_tenths(mm: f64) -> i32 {
    if !mm.is_finite() {
        return 0;
    }
    (mm * 10.0).round().clamp(-500_000.0, 500_000.0) as i32
}

/// Convert millimeters to integer 0.001 mm (micrometer) units safely.
#[inline]
pub fn mm_to_microns(mm: f64) -> i32 {
    if !mm.is_finite() {
        return 0;
    }
    (mm * 1000.0).round().clamp(-50_000_000.0, 50_000_000.0) as i32
}

/// Convert integer 0.1 mm units to millimeters.
#[inline]
pub fn tenths_to_mm(tenths: i32) -> f64 {
    f64::from(tenths) * 0.1
}

/// Split an integer delta `(dx, dy)` evenly into steps whose components never exceed `max_step` in magnitude.
/// The sum of returned steps equals `(dx, dy)` exactly.
pub fn split_delta(dx: i32, dy: i32, max_step: i32) -> Vec<(i32, i32)> {
    let max_step = max_step.max(1);
    let max_abs = dx.abs().max(dy.abs());
    if max_abs <= max_step {
        return vec![(dx, dy)];
    }
    let steps = (max_abs + max_step - 1) / max_step;
    let mut out = Vec::with_capacity(steps as usize);
    let mut prev_x = 0i32;
    let mut prev_y = 0i32;
    for i in 1..=steps {
        let cur_x = ((i64::from(dx) * i64::from(i)) / i64::from(steps)) as i32;
        let cur_y = ((i64::from(dy) * i64::from(i)) / i64::from(steps)) as i32;
        out.push((cur_x - prev_x, cur_y - prev_y));
        prev_x = cur_x;
        prev_y = cur_y;
    }
    out
}

/// Pick the smallest standard Tambour hoop that comfortably fits a design's bounding box.
pub fn select_best_hoop(bounds: BBox) -> HoopSpec {
    if bounds.is_empty() {
        return HoopSpec::hoop_100x100();
    }
    let w = bounds.width();
    let h = bounds.height();
    for hoop in HoopSpec::standard_hoops() {
        if w <= hoop.width_mm + 0.5 && h <= hoop.height_mm + 0.5 {
            return hoop;
        }
    }
    HoopSpec::hoop_360x260()
}

/// Reconstruct a complete `CompiledPlan` (metrics, color stops, density grid, hotspots, warnings)
/// from a decoded stitch sequence and palette.
pub fn build_compiled_plan(
    title: impl Into<String>,
    stitches: Vec<CompiledStitch>,
    palette: Vec<ThreadColor>,
    hoop_override: Option<HoopSpec>,
    fabric: FabricType,
) -> CompiledPlan {
    let title = title.into();
    let palette = if palette.is_empty() {
        ThreadColor::default_palette()
    } else {
        palette
    };

    let mut bounds = BBox::empty();
    let mut total_stitches = 0usize;
    let mut jump_count = 0usize;
    let mut trim_count = 0usize;
    let mut color_changes = 0usize;
    let mut total_thread_mm = 0.0f64;

    let mut color_stops: Vec<ColorStopSummary> = Vec::new();
    let mut active_thread_idx: usize = 0;
    let mut stop_stitch_count: usize = 0;
    let mut stop_trim_count: usize = 0;
    let mut stop_thread_mm: f64 = 0.0;
    let mut stop_start_idx: usize = 0;
    let mut prev_stitch_pt: Option<Point> = None;

    let fallback_palette = ThreadColor::default_palette();
    let resolve_thread = |idx: usize| -> ThreadColor {
        palette
            .get(idx)
            .cloned()
            .unwrap_or_else(|| fallback_palette[idx % fallback_palette.len()].clone())
    };

    for (idx, st) in stitches.iter().enumerate() {
        match st.op {
            StitchOp::Normal => {
                let p = st.point();
                bounds.include(p);
                total_stitches += 1;
                stop_stitch_count += 1;
                if let Some(prev) = prev_stitch_pt {
                    let seg_mm = prev.dist(p);
                    // Physical thread consumption ≈ 2.25× surface stitch length (top + lock + tension).
                    let used = seg_mm * 2.25;
                    total_thread_mm += used;
                    stop_thread_mm += used;
                }
                prev_stitch_pt = Some(p);
            }
            StitchOp::Jump => {
                jump_count += 1;
                prev_stitch_pt = None;
            }
            StitchOp::Trim => {
                trim_count += 1;
                stop_trim_count += 1;
                prev_stitch_pt = None;
            }
            StitchOp::ColorChange { thread_index } => {
                if stop_stitch_count > 0 {
                    color_stops.push(ColorStopSummary {
                        stop_index: color_stops.len(),
                        thread: resolve_thread(active_thread_idx),
                        stitch_count: stop_stitch_count,
                        trim_count: stop_trim_count,
                        thread_length_m: stop_thread_mm / 1000.0,
                        start_stitch: stop_start_idx,
                        end_stitch: idx,
                    });
                    color_changes += 1;
                    stop_stitch_count = 0;
                    stop_trim_count = 0;
                    stop_thread_mm = 0.0;
                    stop_start_idx = idx + 1;
                }
                active_thread_idx = thread_index;
                prev_stitch_pt = None;
            }
            StitchOp::Stop => {
                prev_stitch_pt = None;
            }
            StitchOp::End => {
                prev_stitch_pt = None;
            }
        }
    }

    if stop_stitch_count > 0 {
        color_stops.push(ColorStopSummary {
            stop_index: color_stops.len(),
            thread: resolve_thread(active_thread_idx),
            stitch_count: stop_stitch_count,
            trim_count: stop_trim_count,
            thread_length_m: stop_thread_mm / 1000.0,
            start_stitch: stop_start_idx,
            end_stitch: stitches.len(),
        });
    }

    let norm_bounds = bounds.normalized();
    let width_mm = norm_bounds.width();
    let height_mm = norm_bounds.height();
    let hoop = hoop_override.unwrap_or_else(|| select_best_hoop(bounds));

    // Build 2 mm density grid over normal stitches.
    let (density_grid, hotspots, max_density_per_mm2) = compute_density(&stitches, bounds);

    let exceeds_hoop =
        !bounds.is_empty() && (width_mm > hoop.width_mm + 0.5 || height_mm > hoop.height_mm + 0.5);
    let exceeds_free_tier = total_stitches > FREE_TIER_MAX_STITCHES
        || width_mm > FREE_TIER_MAX_HOOP_MM
        || height_mm > FREE_TIER_MAX_HOOP_MM;

    // 800 SPM base + 6 s per trim + 25 s per color change.
    let est_minutes = (total_stitches as f64) / 800.0
        + (trim_count as f64) * (6.0 / 60.0)
        + (color_changes as f64) * (25.0 / 60.0);

    let mut warnings = Vec::new();
    if exceeds_hoop {
        warnings.push(DiagnosticWarning {
            code: "HOOP_OVERFLOW".into(),
            severity: WarningSeverity::Danger,
            message: format!(
                "Design ({width_mm:.1} x {height_mm:.1} mm) exceeds selected hoop ({:.0} x {:.0} mm).",
                hoop.width_mm, hoop.height_mm
            ),
            location: Some(norm_bounds.center()),
            object_id: None,
        });
    }
    if let Some(worst) = hotspots.first() {
        warnings.push(DiagnosticWarning {
            code: "HIGH_DENSITY".into(),
            severity: worst.severity,
            message: format!(
                "{:.1} needle penetrations/mm2 detected near ({:.1}, {:.1}) mm.",
                worst.penetrations_per_mm2, worst.x, worst.y
            ),
            location: Some(Point::new(worst.x, worst.y)),
            object_id: None,
        });
    }

    let metrics = StitchMetrics {
        total_stitches,
        jump_count,
        trim_count,
        color_changes,
        bounds: norm_bounds,
        width_mm,
        height_mm,
        total_thread_m: total_thread_mm / 1000.0,
        estimated_minutes_800spm: est_minutes,
        max_density_per_mm2,
        exceeds_hoop,
        exceeds_free_tier,
    };

    CompiledPlan {
        title,
        hoop,
        fabric,
        palette,
        stitches,
        color_stops,
        warnings,
        hotspots,
        density_grid,
        metrics,
    }
}

fn compute_density(
    stitches: &[CompiledStitch],
    bounds: BBox,
) -> (DensityGrid, Vec<DensityHotspot>, f32) {
    if bounds.is_empty() {
        return (DensityGrid::default(), Vec::new(), 0.0);
    }
    let cell_mm = 2.0f64;
    let cell_area = (cell_mm * cell_mm) as f32;
    let cols = ((bounds.width() / cell_mm).ceil() as usize + 1).clamp(1, 256);
    let rows = ((bounds.height() / cell_mm).ceil() as usize + 1).clamp(1, 256);
    let eff_cell_x = (bounds.width() / cols as f64).max(cell_mm);
    let eff_cell_y = (bounds.height() / rows as f64).max(cell_mm);
    let eff_area = (eff_cell_x * eff_cell_y) as f32;

    let mut counts = vec![0u32; cols * rows];
    for st in stitches {
        if matches!(st.op, StitchOp::Normal) && st.x.is_finite() && st.y.is_finite() {
            let cx = (((st.x - bounds.min_x) / eff_cell_x).floor() as isize)
                .clamp(0, (cols - 1) as isize) as usize;
            let cy = (((st.y - bounds.min_y) / eff_cell_y).floor() as isize)
                .clamp(0, (rows - 1) as isize) as usize;
            counts[cy * cols + cx] = counts[cy * cols + cx].saturating_add(1);
        }
    }

    let mut values = Vec::with_capacity(counts.len());
    let mut hotspots = Vec::new();
    let mut max_density = 0.0f32;
    let area = eff_area.max(cell_area);

    for (idx, &count) in counts.iter().enumerate() {
        let d = (count as f32) / area;
        values.push(d);
        if d > max_density {
            max_density = d;
        }
        if d >= 5.0 {
            let cx = idx % cols;
            let cy = idx / cols;
            let severity = if d >= 8.0 {
                WarningSeverity::Danger
            } else {
                WarningSeverity::Caution
            };
            hotspots.push(DensityHotspot {
                x: bounds.min_x + (cx as f64 + 0.5) * eff_cell_x,
                y: bounds.min_y + (cy as f64 + 0.5) * eff_cell_y,
                penetrations_per_mm2: d,
                severity,
            });
        }
    }

    hotspots.sort_by(|a, b| {
        b.penetrations_per_mm2
            .partial_cmp(&a.penetrations_per_mm2)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    hotspots.truncate(12);

    let grid = DensityGrid {
        origin_x: bounds.min_x,
        origin_y: bounds.min_y,
        cell_mm: eff_cell_x,
        cols,
        rows,
        values,
    };
    (grid, hotspots, max_density)
}

/// Extract the ordered sequence of threads used by a `CompiledPlan` (one per color stop).
pub fn plan_stop_threads(plan: &CompiledPlan) -> Vec<ThreadColor> {
    if !plan.color_stops.is_empty() {
        return plan.color_stops.iter().map(|s| s.thread.clone()).collect();
    }
    let fallback = ThreadColor::default_palette();
    let resolve = |idx: usize| -> ThreadColor {
        plan.palette
            .get(idx)
            .cloned()
            .unwrap_or_else(|| fallback[idx % fallback.len()].clone())
    };
    let mut out = Vec::new();
    let mut active = 0usize;
    let mut has_normal = false;
    for st in &plan.stitches {
        match st.op {
            StitchOp::Normal => {
                has_normal = true;
            }
            StitchOp::ColorChange { thread_index } => {
                if has_normal {
                    out.push(resolve(active));
                    has_normal = false;
                }
                active = thread_index;
            }
            _ => {}
        }
    }
    if has_normal || out.is_empty() {
        out.push(resolve(active));
    }
    out
}

/// Split a `CompiledPlan`'s stitch stream into color-stop blocks, each paired with its `ThreadColor`.
#[derive(Debug, Clone)]
pub struct ColorBlock {
    pub thread: ThreadColor,
    pub stitches: Vec<CompiledStitch>,
}

pub fn split_plan_into_color_blocks(plan: &CompiledPlan) -> Vec<ColorBlock> {
    let fallback = ThreadColor::default_palette();
    let resolve = |idx: usize| -> ThreadColor {
        plan.palette
            .get(idx)
            .cloned()
            .unwrap_or_else(|| fallback[idx % fallback.len()].clone())
    };

    let mut blocks: Vec<ColorBlock> = Vec::new();
    let mut active_idx: usize = 0;
    let mut current: Vec<CompiledStitch> = Vec::new();
    let mut has_normal = false;

    for &st in &plan.stitches {
        match st.op {
            StitchOp::ColorChange { thread_index } => {
                if has_normal {
                    let stop_thread = plan
                        .color_stops
                        .get(blocks.len())
                        .map(|s| s.thread.clone())
                        .unwrap_or_else(|| resolve(active_idx));
                    blocks.push(ColorBlock {
                        thread: stop_thread,
                        stitches: std::mem::take(&mut current),
                    });
                    has_normal = false;
                } else {
                    current.clear();
                }
                active_idx = thread_index;
            }
            StitchOp::End => break,
            StitchOp::Normal => {
                has_normal = true;
                current.push(st);
            }
            StitchOp::Jump | StitchOp::Trim | StitchOp::Stop => {
                current.push(st);
            }
        }
    }

    if has_normal {
        let stop_thread = plan
            .color_stops
            .get(blocks.len())
            .map(|s| s.thread.clone())
            .unwrap_or_else(|| resolve(active_idx));
        blocks.push(ColorBlock {
            thread: stop_thread,
            stitches: current,
        });
    }

    blocks
}
