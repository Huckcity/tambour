//! Walking skeleton for `tambour-engine` (deepened by Stream A).

use tambour_model::*;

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

pub fn apply_fabric_preset(doc: &mut TambourDocument, fabric: FabricType) {
    doc.fabric = fabric;
    let preset = fabric.preset();
    for obj in &mut doc.objects {
        obj.params.pull_comp_mm = preset.recommended_pull_comp_mm;
        obj.params.density_mm = preset.recommended_density_mm;
        if obj.params.underlay.is_empty() && !matches!(obj.geometry, ObjectGeometry::Run { .. }) {
            obj.params.underlay.push(preset.recommended_underlay);
        }
    }
}

pub fn optimize_sequence(doc: &TambourDocument) -> TambourDocument {
    doc.clone()
}

pub fn compile_document(doc: &TambourDocument) -> TambourResult<CompiledPlan> {
    let mut plan = CompiledPlan::empty(doc.title.clone(), doc.hoop.clone(), doc.fabric);
    plan.palette = if doc.palette.is_empty() {
        ThreadColor::default_palette()
    } else {
        doc.palette.clone()
    };

    let mut current_thread: Option<usize> = None;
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
            let t_idx = plan
                .palette
                .iter()
                .position(|t| t.id == sub.thread_id)
                .unwrap_or(0);
            if current_thread != Some(t_idx) {
                let last = plan
                    .stitches
                    .last()
                    .map_or(Point::new(0.0, 0.0), |s| s.point());
                plan.stitches
                    .push(CompiledStitch::color_change(last.x, last.y, t_idx));
                current_thread = Some(t_idx);
            }
            emit_skeleton_object(&sub, obj_idx, &mut plan.stitches);
        }
    }

    let end_pt = plan
        .stitches
        .last()
        .map_or(Point::new(0.0, 0.0), |s| s.point());
    plan.stitches.push(CompiledStitch::end(end_pt.x, end_pt.y));
    analyze_density(&mut plan);
    Ok(plan)
}

fn emit_skeleton_object(obj: &StitchObject, obj_idx: usize, out: &mut Vec<CompiledStitch>) {
    let pts: Vec<Point> = match &obj.geometry {
        ObjectGeometry::Run { path, .. } => path.flatten(0.2).into_iter().flatten().collect(),
        ObjectGeometry::Satin { rail } => {
            let l: Vec<Point> = rail.left.flatten(0.2).into_iter().flatten().collect();
            let r: Vec<Point> = rail.right.flatten(0.2).into_iter().flatten().collect();
            if l.len() < 2 || r.len() < 2 {
                return;
            }
            let steps = ((l[0].dist(*l.last().unwrap_or(&l[0])) / obj.params.density_mm.max(0.25))
                .ceil() as usize)
                .clamp(4, 500);
            let mut zig = Vec::with_capacity(steps * 2);
            for i in 0..=steps {
                let t = i as f64 / steps as f64;
                let lp = l[0].lerp(*l.last().unwrap_or(&l[0]), t);
                let rp = r[0].lerp(*r.last().unwrap_or(&r[0]), t);
                zig.push(lp);
                zig.push(rp);
            }
            zig
        }
        ObjectGeometry::Fill { outer, .. } => {
            let b = outer.bounds();
            if b.is_empty() {
                return;
            }
            let step = obj.params.density_mm.max(0.3);
            let mut fill_pts = Vec::new();
            let mut y = b.min_y;
            let mut flip = false;
            while y <= b.max_y + 1e-6 {
                let a = Point::new(b.min_x, y);
                let c = Point::new(b.max_x, y);
                if flip {
                    fill_pts.push(c);
                    fill_pts.push(a);
                } else {
                    fill_pts.push(a);
                    fill_pts.push(c);
                }
                flip = !flip;
                y += step;
            }
            fill_pts
        }
        ObjectGeometry::RawStitches { points } => points.clone(),
        ObjectGeometry::Text { .. } | ObjectGeometry::Motif { .. } => Vec::new(),
    };
    if let Some((&first, rest)) = pts.split_first() {
        out.push(CompiledStitch::jump(first.x, first.y, Some(obj_idx)));
        out.push(CompiledStitch::normal(
            first.x,
            first.y,
            Some(obj_idx),
            false,
        ));
        for &p in rest {
            out.push(CompiledStitch::normal(p.x, p.y, Some(obj_idx), false));
        }
    }
}

pub fn analyze_density(plan: &mut CompiledPlan) {
    let mut bounds = BBox::empty();
    let mut total_stitches = 0usize;
    let mut jump_count = 0usize;
    let mut trim_count = 0usize;
    let mut color_changes = 0usize;
    let mut thread_mm = 0.0;
    let mut prev: Option<Point> = None;

    for s in &plan.stitches {
        let p = s.point();
        match s.op {
            StitchOp::Normal => {
                total_stitches += 1;
                bounds.include(p);
                if let Some(pr) = prev {
                    thread_mm += pr.dist(p);
                }
                prev = Some(p);
            }
            StitchOp::Jump => {
                jump_count += 1;
                prev = Some(p);
            }
            StitchOp::Trim => trim_count += 1,
            StitchOp::ColorChange { .. } => color_changes += 1,
            StitchOp::Stop | StitchOp::End => {}
        }
    }

    let nb = bounds.normalized();
    let width_mm = nb.width();
    let height_mm = nb.height();
    let exceeds_hoop = width_mm > plan.hoop.width_mm + 0.5 || height_mm > plan.hoop.height_mm + 0.5;
    let exceeds_free_tier = total_stitches > FREE_TIER_MAX_STITCHES
        || width_mm > FREE_TIER_MAX_HOOP_MM
        || height_mm > FREE_TIER_MAX_HOOP_MM;

    plan.metrics = StitchMetrics {
        total_stitches,
        jump_count,
        trim_count,
        color_changes: color_changes.saturating_sub(1),
        bounds: nb,
        width_mm,
        height_mm,
        total_thread_m: (thread_mm / 1000.0) * 1.18,
        estimated_minutes_800spm: total_stitches as f64 / 800.0 + color_changes as f64 * 0.25,
        max_density_per_mm2: 0.0,
        exceeds_hoop,
        exceeds_free_tier,
    };
}

pub fn split_multi_hoop(
    plan: &CompiledPlan,
    target_hoop: &HoopSpec,
    _overlap_mm: f64,
) -> TambourResult<Vec<HoopTile>> {
    Ok(vec![HoopTile {
        index: 0,
        label: "Hoop 1".into(),
        row: 0,
        col: 0,
        offset_x: 0.0,
        offset_y: 0.0,
        registration_marks: Vec::new(),
        hoop: target_hoop.clone(),
        plan: plan.clone(),
    }])
}
