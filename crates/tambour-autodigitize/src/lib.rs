//! Walking skeleton for `tambour-autodigitize` (deepened by Stream C).

use tambour_model::*;

pub fn auto_digitize_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    options: &AutoDigitizeOptions,
) -> TambourResult<TambourDocument> {
    if width == 0 || height == 0 || rgba.len() < (width as usize * height as usize * 4) {
        return Err(TambourError::InvalidInput(
            "Invalid RGBA buffer dimensions".into(),
        ));
    }
    let mut doc = TambourDocument::new("autodigitized", "Auto-Digitized Artwork");
    doc.fabric = options.fabric;
    let matched = tambour_lettering::nearest_thread(options.brand, rgba[0], rgba[1], rgba[2]);
    let thread_id = doc.ensure_thread(matched);
    doc.objects.push(StitchObject {
        id: "ad_0".into(),
        name: "Region 1".into(),
        thread_id,
        visible: true,
        locked: false,
        group: None,
        geometry: ObjectGeometry::Fill {
            outer: BezierPath::circle(Point::new(0.0, 0.0), options.target_width_mm * 0.4),
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        params: StitchParams::fill_default(30.0),
    });
    Ok(doc)
}

pub fn auto_digitize_image_bytes(
    bytes: &[u8],
    options: &AutoDigitizeOptions,
) -> TambourResult<TambourDocument> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| TambourError::Format {
            format: "image".into(),
            message: e.to_string(),
        })?
        .to_rgba8();
    auto_digitize_rgba(img.as_raw(), img.width(), img.height(), options)
}

pub fn auto_digitize_svg(
    _svg: &str,
    options: &AutoDigitizeOptions,
) -> TambourResult<TambourDocument> {
    let mut doc = TambourDocument::new("svg_autodigitized", "Auto-Digitized SVG");
    doc.fabric = options.fabric;
    Ok(doc)
}

pub fn generate_sample_sunset_png() -> Vec<u8> {
    let mut img = image::RgbaImage::new(128, 128);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let dx = x as f32 - 64.0;
        let dy = y as f32 - 64.0;
        if dx * dx + dy * dy <= 52.0 * 52.0 {
            *px = if y < 68 {
                image::Rgba([226, 134, 62, 255])
            } else {
                image::Rgba([27, 42, 74, 255])
            };
        } else {
            *px = image::Rgba([0, 0, 0, 0]);
        }
    }
    let mut out = Vec::new();
    let _ = img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png);
    out
}
