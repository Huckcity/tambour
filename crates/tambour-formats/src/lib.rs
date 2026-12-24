//! Industrial binary machine embroidery codecs, SVG vector import/export,
//! photorealistic 3D physical thread PNG renderer, and printable PDF operator run-sheet generator.
//!
//! Supported formats:
//! - Tajima `.DST` (full binary read & write)
//! - Brother / Babylock `.PES` v1–v6 & `.PEC` (full binary read & write)
//! - Janome `.JEF` (full binary read & write)
//! - Melco / Bernina `.EXP` (full binary read & write)
//! - Husqvarna Viking / Pfaff `.VP3` (full binary read & write)
//! - Scalable Vector Graphics `.SVG` (layered stitched export & full vector path import)
//! - Photorealistic 3D Physical Thread `.PNG` software renderer
//! - Printable PDF 1.4 Operator Production Run Sheet `.PDF`

pub mod common;
pub mod dst;
pub mod exp;
pub mod jef;
pub mod palettes;
pub mod pdf_sheet;
pub mod pes;
pub mod render_png;
pub mod svg;
pub mod vp3;

use tambour_model::{
    CompiledPlan, FormatCodec, MachineFormat, ObjectGeometry, Point, StitchObject, StitchOp,
    StitchParams, TambourDocument, TambourError, TambourResult,
};

use crate::common::{format_err, split_plan_into_color_blocks};

/// Default implementation of [`tambour_model::FormatCodec`] backed by all codecs in this crate.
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

/// Decode a machine embroidery binary file into a [`CompiledPlan`].
pub fn decode_machine(format: MachineFormat, bytes: &[u8]) -> TambourResult<CompiledPlan> {
    if bytes.is_empty() {
        return Err(format_err(format.extension(), "Empty file"));
    }
    match format {
        MachineFormat::Dst => dst::decode_dst(bytes),
        MachineFormat::Pes => pes::decode_pes(bytes),
        MachineFormat::Jef => jef::decode_jef(bytes),
        MachineFormat::Exp => exp::decode_exp(bytes),
        MachineFormat::Vp3 => vp3::decode_vp3(bytes),
        other => Err(TambourError::UnsupportedFormat(format!(
            "Decoding .{} directly into CompiledPlan is not supported",
            other.extension()
        ))),
    }
}

/// Encode a [`CompiledPlan`] into the requested machine binary, SVG, 3D preview PNG, PDF run sheet, or `.tmb` JSON.
pub fn encode_machine(format: MachineFormat, plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
    match format {
        MachineFormat::Dst => dst::encode_dst(plan),
        MachineFormat::Pes => pes::encode_pes(plan),
        MachineFormat::Jef => jef::encode_jef(plan),
        MachineFormat::Exp => exp::encode_exp(plan),
        MachineFormat::Vp3 => vp3::encode_vp3(plan),
        MachineFormat::Svg => Ok(export_svg(plan).into_bytes()),
        MachineFormat::Png => render_preview_png(plan, 800, 800),
        MachineFormat::Pdf => render_operator_pdf(plan),
        MachineFormat::Tmb => {
            let doc = plan_to_document(plan);
            let json = doc.to_json_pretty()?;
            Ok(json.into_bytes())
        }
    }
}

/// Convert a decoded or compiled [`CompiledPlan`] into an editable [`TambourDocument`],
/// grouping continuous stitch runs per color stop with their corresponding threads.
pub fn plan_to_document(plan: &CompiledPlan) -> TambourDocument {
    let mut doc = TambourDocument::new("imported", plan.title.clone());
    doc.hoop = plan.hoop.clone();
    doc.fabric = plan.fabric;
    doc.palette.clear();

    let blocks = split_plan_into_color_blocks(plan);
    let mut obj_idx = 0usize;

    for (stop_i, block) in blocks.into_iter().enumerate() {
        let thread_id = doc.ensure_thread(block.thread);

        let mut run_pts: Vec<Point> = Vec::new();
        for st in block.stitches {
            match st.op {
                StitchOp::Normal => run_pts.push(st.point()),
                StitchOp::Jump | StitchOp::Trim | StitchOp::Stop => {
                    if run_pts.len() >= 2 {
                        obj_idx += 1;
                        doc.objects.push(StitchObject {
                            id: format!("imported_{obj_idx}"),
                            name: format!("Stop {} Segment {obj_idx}", stop_i + 1),
                            thread_id: thread_id.clone(),
                            visible: true,
                            locked: false,
                            group: Some(format!("stop_{}", stop_i + 1)),
                            geometry: ObjectGeometry::RawStitches {
                                points: std::mem::take(&mut run_pts),
                            },
                            params: StitchParams::default(),
                        });
                    } else {
                        run_pts.clear();
                    }
                }
                StitchOp::ColorChange { .. } | StitchOp::End => {}
            }
        }
        if !run_pts.is_empty() {
            obj_idx += 1;
            doc.objects.push(StitchObject {
                id: format!("imported_{obj_idx}"),
                name: format!("Stop {} Segment {obj_idx}", stop_i + 1),
                thread_id,
                visible: true,
                locked: false,
                group: Some(format!("stop_{}", stop_i + 1)),
                geometry: ObjectGeometry::RawStitches { points: run_pts },
                params: StitchParams::default(),
            });
        }
    }

    if doc.palette.is_empty() {
        doc.palette = plan.palette.clone();
    }
    doc
}

/// Export a [`CompiledPlan`] as a layered, presentation-grade SVG document.
pub fn export_svg(plan: &CompiledPlan) -> String {
    svg::export_svg(plan)
}

/// Import an SVG vector document and normalize it into a [`TambourDocument`] centered on `(0, 0)`.
pub fn import_svg_paths(svg_str: &str, target_width_mm: f64) -> TambourResult<TambourDocument> {
    svg::import_svg_paths(svg_str, target_width_mm)
}

/// Render a [`CompiledPlan`] as a photorealistic 3D stitched thread PNG image.
pub fn render_preview_png(
    plan: &CompiledPlan,
    width_px: u32,
    height_px: u32,
) -> TambourResult<Vec<u8>> {
    render_png::render_preview_png(plan, width_px, height_px)
}

/// Generate a printable PDF 1.4 Operator Production Run Sheet with embedded 3D stitched preview.
pub fn render_operator_pdf(plan: &CompiledPlan) -> TambourResult<Vec<u8>> {
    pdf_sheet::render_operator_pdf(plan)
}
