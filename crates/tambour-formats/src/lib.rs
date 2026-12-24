//! Walking skeleton for `tambour-formats` (deepened by Stream B).

use tambour_model::*;

#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultFormatCodec;

impl FormatCodec for DefaultFormatCodec {
    fn decode_machine(&self, format: MachineFormat, bytes: &[u8]) -> TambourResult<CompiledPlan> {
        decode_machine(format, bytes)
    }

    fn encode_machine(&self, format: MachineFormat, plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
        encode_machine(format, plan)
    }

    fn render_preview_png(
        &self,
        plan: &CompiledPlan,
        width_px: u32,
        height_px: u32,
    ) -> TambourResult<Vec<u8>> {
        render_preview_png(plan, width_px, height_px)
    }

    fn render_operator_pdf(&self, plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
        render_operator_pdf(plan)
    }
}

pub fn decode_machine(format: MachineFormat, bytes: &[u8]) -> TambourResult<CompiledPlan> {
    if bytes.is_empty() {
        return Err(TambourError::Format {
            format: format.extension().into(),
            message: "Empty file".into(),
        });
    }
    Ok(CompiledPlan::empty(
        format!("Imported .{}", format.extension()),
        HoopSpec::hoop_100x100(),
        FabricType::RawLinen,
    ))
}

pub fn encode_machine(format: MachineFormat, plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
    match format {
        MachineFormat::Dst => {
            let mut out = vec![b' '; 512];
            let label = format!(
                "LA:{:<16}\r",
                plan.title.chars().take(16).collect::<String>()
            );
            out[..label.len().min(512)].copy_from_slice(&label.as_bytes()[..label.len().min(512)]);
            out.extend_from_slice(&[0x00, 0x00, 0xF3]);
            Ok(out)
        }
        MachineFormat::Svg => Ok(export_svg(plan).into_bytes()),
        MachineFormat::Png => render_preview_png(plan, 640, 640),
        MachineFormat::Pdf => render_operator_pdf(plan),
        _ => Ok(vec![0x00, 0x00, 0xF3]),
    }
}

pub fn plan_to_document(plan: &CompiledPlan) -> TambourDocument {
    let mut doc = TambourDocument::new("imported", plan.title.clone());
    doc.hoop = plan.hoop.clone();
    doc.fabric = plan.fabric;
    doc.palette = plan.palette.clone();
    let pts: Vec<Point> = plan
        .stitches
        .iter()
        .filter(|s| matches!(s.op, StitchOp::Normal))
        .map(|s| s.point())
        .collect();
    if !pts.is_empty() {
        doc.objects.push(StitchObject {
            id: "imported_0".into(),
            name: "Imported Stitches".into(),
            thread_id: doc
                .palette
                .first()
                .map_or_else(|| "t_navy".into(), |t| t.id.clone()),
            visible: true,
            locked: false,
            group: None,
            geometry: ObjectGeometry::RawStitches { points: pts },
            params: StitchParams::default(),
        });
    }
    doc
}

pub fn export_svg(plan: &CompiledPlan) -> String {
    let mut svg =
        String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-60 -60 120 120\">");
    svg.push_str("<rect x=\"-60\" y=\"-60\" width=\"120\" height=\"120\" fill=\"#F5F0E6\"/>");
    svg.push_str("<polyline fill=\"none\" stroke=\"#1B2A4A\" stroke-width=\"0.4\" points=\"");
    for s in &plan.stitches {
        if matches!(s.op, StitchOp::Normal) {
            svg.push_str(&format!("{:.2},{:.2} ", s.x, -s.y));
        }
    }
    svg.push_str("\"/></svg>");
    svg
}

pub fn import_svg_paths(_svg: &str, _target_width_mm: f64) -> TambourResult<TambourDocument> {
    Ok(TambourDocument::new("svg_import", "Imported SVG"))
}

pub fn render_preview_png(
    _plan: &CompiledPlan,
    width_px: u32,
    height_px: u32,
) -> TambourResult<Vec<u8>> {
    let w = width_px.clamp(32, 4096);
    let h = height_px.clamp(32, 4096);
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| TambourError::Format {
            format: "png".into(),
            message: e.to_string(),
        })?;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        for px in pixels.as_chunks_mut::<4>().0 {
            *px = [245, 240, 230, 255];
        }
        writer
            .write_image_data(&pixels)
            .map_err(|e| TambourError::Format {
                format: "png".into(),
                message: e.to_string(),
            })?;
    }
    Ok(buf)
}

pub fn render_operator_pdf(plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
    Ok(format!("%PDF-1.4\n% Tambour Run Sheet: {}\n%%EOF\n", plan.title).into_bytes())
}
