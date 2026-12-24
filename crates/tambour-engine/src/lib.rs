//! Industrial-grade computational embroidery stitch compiler (`tambour-engine`).
//!
//! Compiles parametric `.tmb` `TambourDocument` layers into machine-safe `CompiledPlan`
//! stitch sequences with:
//! - True 2-rail Bézier satin columns (rung sync, pull comp, short-stitch corners, auto-split)
//! - All 7 fill patterns (`TatamiStandard`, `TatamiBrick`, `Wave`, `Contour`, `Ripple`,
//!   `CrossStitch`, `Stipple`) with exact hole clipping and interior travel routing
//! - All 6 run styles (`Single`, `TripleBean`, `Backstitch`, `StemStitch`, `SatinBorder`,
//!   `MotifRun`)
//! - All 6 underlay kinds + 3-step micro tie-in/tie-off lock stitches
//! - Z-order-safe sequence optimization & smart trim/jump transitions
//! - 1.0 mm² spatial density heatmap & needle-break diagnostics
//! - Multi-hoop grid splitting with stitched `+` alignment registration crosses

pub mod density;
pub mod multihoop;
pub mod optimizer;
pub mod poly;
pub mod run;
pub mod satin;
pub mod tatami;
pub mod underlay;

use tambour_model::*;

use crate::optimizer::CompiledObjectRuns;

/// A continuous sequence of needle penetrations belonging to one pass (underlay or top stitch)
/// of a compiled object.
#[derive(Debug, Clone, PartialEq)]
pub struct StitchRun {
    pub points: Vec<Point>,
    pub is_underlay: bool,
    pub lock_start: bool,
    pub lock_end: bool,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultStitchCompiler;

impl StitchCompiler for DefaultStitchCompiler {
    fn compile_document(&self, doc: &TambourDocument) -> TambourResult<CompiledPlan> {
        compile_document(doc)
    }

    fn optimize_sequence(&self, doc: &TambourDocument) -> TambourDocument {
        optimize_sequence(doc)
    }

    fn split_multi_hoop(
        &self,
        plan: &CompiledPlan,
        target_hoop: &HoopSpec,
        overlap_mm: f64,
    ) -> TambourResult<Vec<HoopTile>> {
        split_multi_hoop(plan, target_hoop, overlap_mm)
    }
}

/// Apply a fabric preset's recommended pull compensation, density, and underlay across the
/// document while preserving plain running-stitch objects.
pub fn apply_fabric_preset(doc: &mut TambourDocument, fabric: FabricType) {
    doc.fabric = fabric;
    let preset = fabric.preset();
    for obj in &mut doc.objects {
        let is_plain_run = matches!(
            obj.geometry,
            ObjectGeometry::Run { style, .. } if style != RunStyle::SatinBorder
        );
        if !is_plain_run {
            obj.params.pull_comp_mm = preset.recommended_pull_comp_mm;
            obj.params.density_mm = preset.recommended_density_mm;
            if obj.params.underlay.is_empty() {
                obj.params.underlay.push(preset.recommended_underlay);
            }
        }
    }
}

/// Minimize thread color changes and travel jumps while preserving z-order dependencies
/// between overlapping layers.
pub fn optimize_sequence(doc: &TambourDocument) -> TambourDocument {
    optimizer::optimize_sequence(doc)
}

/// Compile a full `TambourDocument` into a verified, machine-safe `CompiledPlan`.
pub fn compile_document(doc: &TambourDocument) -> TambourResult<CompiledPlan> {
    let mut plan = CompiledPlan::empty(doc.title.clone(), doc.hoop.clone(), doc.fabric);
    plan.palette = if doc.palette.is_empty() {
        ThreadColor::default_palette()
    } else {
        doc.palette.clone()
    };

    let mut compiled_objects: Vec<CompiledObjectRuns> = Vec::with_capacity(doc.objects.len());

    for (obj_idx, obj) in doc.objects.iter().enumerate() {
        if !obj.visible {
            continue;
        }
        let expanded: Vec<StitchObject> = match &obj.geometry {
            ObjectGeometry::Text { .. } => tambour_lettering::expand_text(obj),
            ObjectGeometry::Motif { .. } => tambour_lettering::expand_motif(obj),
            _ => vec![obj.clone()],
        };

        for sub in expanded {
            if !sub.visible {
                continue;
            }
            let thread_index = plan
                .palette
                .iter()
                .position(|t| t.id == sub.thread_id)
                .unwrap_or(0);
            let runs = compile_stitch_object(&sub);
            if runs.is_empty() {
                continue;
            }
            let is_raw = matches!(sub.geometry, ObjectGeometry::RawStitches { .. });
            compiled_objects.push(CompiledObjectRuns {
                object_index: obj_idx,
                thread_index,
                trim_after: sub.params.trim_after,
                lock_stitches: !is_raw && sub.params.lock_stitches,
                runs,
            });
        }
    }

    optimizer::emit_plan_stitches(&compiled_objects, &mut plan.stitches);
    analyze_density(&mut plan);
    Ok(plan)
}

/// Compile a single leaf `StitchObject` (after Text/Motif expansion) into `StitchRun`s.
pub fn compile_stitch_object(obj: &StitchObject) -> Vec<StitchRun> {
    match &obj.geometry {
        ObjectGeometry::Run {
            path,
            style,
            width_mm,
        } => run::compile_run(path, *style, *width_mm, &obj.params),
        ObjectGeometry::Satin { rail } => satin::compile_satin(rail, &obj.params),
        ObjectGeometry::Fill {
            outer,
            holes,
            pattern,
        } => tatami::compile_fill(outer, holes, *pattern, &obj.params),
        ObjectGeometry::RawStitches { points } => {
            if points.is_empty() {
                Vec::new()
            } else {
                vec![StitchRun {
                    points: points.clone(),
                    is_underlay: false,
                    lock_start: false,
                    lock_end: false,
                }]
            }
        }
        ObjectGeometry::Text { .. } | ObjectGeometry::Motif { .. } => Vec::new(),
    }
}

/// Analyze stitch density, color stops, needle-break hotspots, diagnostics, and production metrics.
pub fn analyze_density(plan: &mut CompiledPlan) {
    density::analyze_density(plan);
}

/// Partition an oversized `CompiledPlan` into overlapping `target_hoop` tiles with stitched
/// `+` alignment registration crosses.
pub fn split_multi_hoop(
    plan: &CompiledPlan,
    target_hoop: &HoopSpec,
    overlap_mm: f64,
) -> TambourResult<Vec<HoopTile>> {
    multihoop::split_multi_hoop(plan, target_hoop, overlap_mm)
}
