//! Perceptual CIELAB raster and vector auto-digitizing pipeline for Tambour.
//!
//! Converts RGBA buffers, PNG/JPEG image bytes, or SVG artwork into parametric
//! [`TambourDocument`] embroidery projects with matched physical thread spools,
//! exact hole extraction, cubic Bézier contours, and automatic Fill / Satin / Run
//! stitch classification.

pub mod classify;
pub mod color;
pub mod quantize;
pub mod sample;
pub mod svg_auto;
pub mod trace;

use tambour_model::{
    AutoDigitizeOptions, BBox, TambourDocument, TambourError, TambourResult, ThreadColor,
};

use crate::classify::classify_and_sequence;
use crate::quantize::quantize_image;
use crate::svg_auto::select_hoop_for_bounds;
use crate::trace::{PixelToMm, extract_connected_regions, remove_specks, trace_region};

/// Auto-digitize a raw 8-bit RGBA image buffer into a parametric [`TambourDocument`].
pub fn auto_digitize_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    options: &AutoDigitizeOptions,
) -> TambourResult<TambourDocument> {
    if !options.target_width_mm.is_finite() || options.target_width_mm <= 0.0 {
        return Err(TambourError::InvalidInput(
            "target_width_mm must be positive and finite".into(),
        ));
    }

    // 1. Downscale (cap 320px), detect background, edge-preserving smooth, CIELAB k-means++,
    //    and snap cluster centroids to distinct physical spools in `options.brand`.
    let mut quantized = quantize_image(rgba, width, height, options)?;

    // Compute pixel -> millimeter coordinate transform centered on the foreground bounding box
    // and bounded cleanly within `options.target_width_mm` (preserving aspect ratio).
    let (min_x, min_y, max_x, max_y) = quantized.fg_bounds;
    let fg_w_px = (max_x - min_x + 1) as f64;
    let fg_h_px = (max_y - min_y + 1) as f64;
    let max_fg_span = fg_w_px.max(fg_h_px).max(1.0);
    let mm_per_px = options.target_width_mm / max_fg_span;

    let mapping = PixelToMm {
        center_x_px: 0.5 * (min_x as f64 + (max_x + 1) as f64),
        center_y_px: 0.5 * (min_y as f64 + (max_y + 1) as f64),
        mm_per_px,
    };

    // 2. Remove tiny confetti specks smaller than `options.min_region_area_mm2` by merging
    //    into their dominant surrounding neighbor color.
    remove_specks(
        &mut quantized.labels,
        quantized.width,
        quantized.height,
        mm_per_px,
        options.min_region_area_mm2,
    );

    // 3. Extract 4-connected regions and trace exact outer + interior hole contours via
    //    marching squares, Taubin/Chaikin smoothing, Douglas-Peucker, and cubic Bézier fitting.
    let regions = extract_connected_regions(&quantized.labels, quantized.width, quantized.height);
    if regions.is_empty() {
        return Err(TambourError::InvalidInput(
            "No stitchable foreground regions remained after cleanup".into(),
        ));
    }

    let min_hole_area = (options.min_region_area_mm2 * 0.30).clamp(0.4, 2.5);
    let mut traced = Vec::with_capacity(regions.len());
    for region in regions {
        if let Some(t) = trace_region(region, mapping, options.smoothing, min_hole_area) {
            traced.push(t);
        }
    }

    if traced.is_empty() {
        return Err(TambourError::InvalidInput(
            "Failed to trace valid contours from image".into(),
        ));
    }

    // 4. Classify regions via 2D EDT + Zhang-Suen skeleton into Run (TripleBean), Satin,
    //    or Fill (varied tatami angles + holes), apply fabric presets & back-to-front ordering.
    let (used_palette, objects) =
        classify_and_sequence(traced, &quantized.threads, mapping, options);
    if objects.is_empty() {
        return Err(TambourError::InvalidInput(
            "No valid embroidery stitch objects could be generated".into(),
        ));
    }

    let mut total_bounds = BBox::empty();
    for obj in &objects {
        total_bounds = total_bounds.union(obj.geometry.approx_bounds());
    }

    let mut doc = TambourDocument::new("autodigitized", "Auto-Digitized Artwork");
    doc.fabric = options.fabric;
    doc.hoop = select_hoop_for_bounds(total_bounds);
    doc.palette = if used_palette.is_empty() {
        ThreadColor::default_palette()
    } else {
        used_palette
    };
    doc.objects = objects;

    Ok(doc)
}

/// Decode encoded raster image bytes (PNG or JPEG) and auto-digitize into a [`TambourDocument`].
pub fn auto_digitize_image_bytes(
    bytes: &[u8],
    options: &AutoDigitizeOptions,
) -> TambourResult<TambourDocument> {
    if bytes.is_empty() {
        return Err(TambourError::InvalidInput(
            "Image byte buffer is empty".into(),
        ));
    }
    let img = image::load_from_memory(bytes)
        .map_err(|e| TambourError::Format {
            format: "image".into(),
            message: e.to_string(),
        })?
        .to_rgba8();
    auto_digitize_rgba(img.as_raw(), img.width(), img.height(), options)
}

/// Parse and auto-digitize an SVG vector document into a [`TambourDocument`].
pub fn auto_digitize_svg(
    svg: &str,
    options: &AutoDigitizeOptions,
) -> TambourResult<TambourDocument> {
    svg_auto::digitize_svg(svg, options)
}

/// Generate the built-in 256×256 coastal sunset circular badge PNG for Showcase #17.
pub fn generate_sample_sunset_png() -> Vec<u8> {
    sample::generate_sample_sunset_png()
}
