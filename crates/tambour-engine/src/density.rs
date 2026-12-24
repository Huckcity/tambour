//! Spatial stitch density analyzer, needle-break hotspot detector, diagnostics, and metrics.
//!
//! Builds a 1.0 mm² resolution `DensityGrid`, flags `Caution` (>= 6.0 penetrations/mm²) and
//! `Danger` (>= 9.0 penetrations/mm²) hotspots, emits actionable `DiagnosticWarning`s, and
//! calculates accurate thread consumption (1.18× top+bobbin) and 800 SPM production time.

use std::cmp::Ordering;
use tambour_model::{
    BBox, CompiledPlan, DensityGrid, DensityHotspot, DiagnosticWarning, FREE_TIER_MAX_HOOP_MM,
    FREE_TIER_MAX_STITCHES, HoopShape, Point, StitchMetrics, StitchOp, WarningSeverity,
};

use crate::optimizer;

/// Density threshold for caution warning (penetrations per mm²).
pub const DENSITY_CAUTION_THRESHOLD: f32 = 6.0;
/// Density threshold for needle-break danger warning (penetrations per mm²).
pub const DENSITY_DANGER_THRESHOLD: f32 = 9.0;
/// Threshold below which consecutive normal stitches are flagged as tiny (mm).
pub const TINY_STITCH_THRESHOLD_MM: f64 = 0.35;
/// Threshold above which consecutive normal stitches are flagged as long unsplit jumps (mm).
pub const LONG_STITCH_THRESHOLD_MM: f64 = 12.1;

/// Analyze a `CompiledPlan` in place: rebuild `color_stops`, populate the 1.0 mm² `density_grid`,
/// detect `hotspots`, emit `warnings`, and compute accurate `metrics`.
pub fn analyze_density(plan: &mut CompiledPlan) {
    plan.color_stops = optimizer::build_color_stops(&plan.stitches, &plan.palette);
    plan.hotspots.clear();
    plan.warnings.clear();

    let mut bounds = BBox::empty();
    let mut total_stitches = 0usize;
    let mut jump_count = 0usize;
    let mut trim_count = 0usize;
    let mut thread_mm = 0.0;
    let mut prev_pos: Option<Point> = None;
    let mut prev_was_normal = false;

    let mut tiny_count = 0usize;
    let mut first_tiny_loc: Option<Point> = None;
    let mut long_count = 0usize;
    let mut max_stitch_len = 0.0_f64;
    let mut first_long_loc: Option<Point> = None;

    for s in &plan.stitches {
        let p = s.point();
        match s.op {
            StitchOp::Normal => {
                total_stitches += 1;
                bounds.include(p);
                if let Some(pr) = prev_pos {
                    let d = pr.dist(p);
                    thread_mm += d;
                    if prev_was_normal {
                        if d > 1e-6 && d < TINY_STITCH_THRESHOLD_MM {
                            tiny_count += 1;
                            if first_tiny_loc.is_none() {
                                first_tiny_loc = Some(p);
                            }
                        } else if d > LONG_STITCH_THRESHOLD_MM {
                            long_count += 1;
                            if d > max_stitch_len {
                                max_stitch_len = d;
                            }
                            if first_long_loc.is_none() {
                                first_long_loc = Some(pr.lerp(p, 0.5));
                            }
                        }
                    }
                }
                prev_pos = Some(p);
                prev_was_normal = true;
            }
            StitchOp::Jump => {
                jump_count += 1;
                prev_pos = Some(p);
                prev_was_normal = false;
            }
            StitchOp::Trim => {
                trim_count += 1;
                prev_was_normal = false;
            }
            StitchOp::ColorChange { .. } => {
                prev_pos = Some(p);
                prev_was_normal = false;
            }
            StitchOp::Stop | StitchOp::End => {
                prev_was_normal = false;
            }
        }
    }

    let nb = bounds.normalized();
    let width_mm = nb.width();
    let height_mm = nb.height();

    // Build 1.0 mm² spatial density grid over compiled normal stitches.
    let (grid, max_density, hotspots) = build_density_grid(&plan.stitches, nb, total_stitches);
    plan.density_grid = grid;
    plan.hotspots = hotspots;

    // Hoop overflow check: verify both total span AND origin-centered hoop boundary.
    let exceeds_hoop = check_hoop_overflow(&plan.hoop, nb, &plan.stitches, total_stitches);
    let exceeds_free_tier = total_stitches > FREE_TIER_MAX_STITCHES
        || width_mm > FREE_TIER_MAX_HOOP_MM
        || height_mm > FREE_TIER_MAX_HOOP_MM;

    let color_changes = plan.color_stops.len().saturating_sub(1);
    let total_thread_m = (thread_mm / 1000.0) * 1.18;
    // Realistic production time at 800 SPM + 15 s per color change + 4 s per trim.
    let estimated_minutes_800spm = total_stitches as f64 / 800.0
        + (color_changes as f64 * 15.0 + trim_count as f64 * 4.0) / 60.0;

    plan.metrics = StitchMetrics {
        total_stitches,
        jump_count,
        trim_count,
        color_changes,
        bounds: nb,
        width_mm,
        height_mm,
        total_thread_m,
        estimated_minutes_800spm,
        max_density_per_mm2: max_density,
        exceeds_hoop,
        exceeds_free_tier,
    };

    // Emit structured DiagnosticWarnings.
    emit_density_warnings(&plan.hotspots, &mut plan.warnings);

    if tiny_count > 0 {
        plan.warnings.push(DiagnosticWarning {
            code: "TINY_STITCHES".into(),
            severity: WarningSeverity::Caution,
            message: format!(
                "{tiny_count} micro-stitches under {TINY_STITCH_THRESHOLD_MM:.2} mm detected (may cause thread shredding or nesting)."
            ),
            location: first_tiny_loc,
            object_id: None,
        });
    }

    if long_count > 0 {
        plan.warnings.push(DiagnosticWarning {
            code: "LONG_STITCHES".into(),
            severity: WarningSeverity::Danger,
            message: format!(
                "{long_count} unsplit stitches exceed {LONG_STITCH_THRESHOLD_MM:.1} mm (max {max_stitch_len:.1} mm; enable Auto-Split to prevent snagging)."
            ),
            location: first_long_loc,
            object_id: None,
        });
    }

    if exceeds_hoop {
        plan.warnings.push(DiagnosticWarning {
            code: "HOOP_OVERFLOW".into(),
            severity: WarningSeverity::Danger,
            message: format!(
                "Design ({width_mm:.1} × {height_mm:.1} mm) exceeds selected hoop '{}' ({:.0} × {:.0} mm). Use Multi-Hoop Split or choose a larger hoop.",
                plan.hoop.name, plan.hoop.width_mm, plan.hoop.height_mm
            ),
            location: Some(nb.center()),
            object_id: None,
        });
    }

    if jump_count > 30 || (jump_count > 12 && jump_count * 25 > total_stitches.max(1)) {
        plan.warnings.push(DiagnosticWarning {
            code: "HIGH_JUMPS".into(),
            severity: WarningSeverity::Caution,
            message: format!(
                "High jump count ({jump_count} jumps for {total_stitches} stitches). Run Sequence Optimizer to group nearby same-color layers."
            ),
            location: None,
            object_id: None,
        });
    }

    if exceeds_free_tier {
        plan.warnings.push(DiagnosticWarning {
            code: "FREE_TIER_LIMIT".into(),
            severity: WarningSeverity::Info,
            message: format!(
                "Design exceeds Free tier starter cap ({total_stitches} stitches, {width_mm:.1} × {height_mm:.1} mm; Free allows up to {FREE_TIER_MAX_STITCHES} stitches in a 100 × 100 mm hoop)."
            ),
            location: None,
            object_id: None,
        });
    }
}

fn build_density_grid(
    stitches: &[tambour_model::CompiledStitch],
    bounds: BBox,
    total_stitches: usize,
) -> (DensityGrid, f32, Vec<DensityHotspot>) {
    if total_stitches == 0 {
        return (
            DensityGrid {
                origin_x: 0.0,
                origin_y: 0.0,
                cell_mm: 1.0,
                cols: 0,
                rows: 0,
                values: Vec::new(),
            },
            0.0,
            Vec::new(),
        );
    }

    let cell_mm = 1.0_f64;
    let origin_x = bounds.min_x.floor();
    let origin_y = bounds.min_y.floor();
    let cols = ((bounds.max_x.ceil() - origin_x).max(1.0) as usize).min(2000);
    let rows = ((bounds.max_y.ceil() - origin_y).max(1.0) as usize).min(2000);

    let mut values = vec![0.0_f32; cols * rows];
    for s in stitches {
        if s.op != StitchOp::Normal {
            continue;
        }
        let col = ((s.x - origin_x) / cell_mm).floor() as isize;
        let row = ((s.y - origin_y) / cell_mm).floor() as isize;
        if col >= 0 && (col as usize) < cols && row >= 0 && (row as usize) < rows {
            values[row as usize * cols + col as usize] += 1.0;
        }
    }

    let mut max_density = 0.0_f32;
    let mut hotspots = Vec::new();

    for r in 0..rows {
        for c in 0..cols {
            let v = values[r * cols + c];
            if v > max_density {
                max_density = v;
            }
            if v >= DENSITY_DANGER_THRESHOLD {
                hotspots.push(DensityHotspot {
                    x: origin_x + (c as f64 + 0.5) * cell_mm,
                    y: origin_y + (r as f64 + 0.5) * cell_mm,
                    penetrations_per_mm2: v,
                    severity: WarningSeverity::Danger,
                });
            } else if v >= DENSITY_CAUTION_THRESHOLD {
                hotspots.push(DensityHotspot {
                    x: origin_x + (c as f64 + 0.5) * cell_mm,
                    y: origin_y + (r as f64 + 0.5) * cell_mm,
                    penetrations_per_mm2: v,
                    severity: WarningSeverity::Caution,
                });
            }
        }
    }

    hotspots.sort_by(|a, b| {
        b.penetrations_per_mm2
            .partial_cmp(&a.penetrations_per_mm2)
            .unwrap_or(Ordering::Equal)
    });

    let grid = DensityGrid {
        origin_x,
        origin_y,
        cell_mm,
        cols,
        rows,
        values,
    };
    (grid, max_density, hotspots)
}

fn emit_density_warnings(hotspots: &[DensityHotspot], warnings: &mut Vec<DiagnosticWarning>) {
    let danger_spots: Vec<&DensityHotspot> = hotspots
        .iter()
        .filter(|h| h.severity == WarningSeverity::Danger)
        .collect();
    if let Some(worst) = danger_spots.first() {
        warnings.push(DiagnosticWarning {
            code: "DENSITY_DANGER".into(),
            severity: WarningSeverity::Danger,
            message: format!(
                "Needle-break density risk: {:.0} penetrations/mm² at ({:.1}, {:.1}) mm ({} danger cells >= {:.0}/mm²). Reduce overlapping layers or enable short-stitch corners.",
                worst.penetrations_per_mm2,
                worst.x,
                worst.y,
                danger_spots.len(),
                DENSITY_DANGER_THRESHOLD
            ),
            location: Some(Point::new(worst.x, worst.y)),
            object_id: None,
        });
    }

    let caution_spots: Vec<&DensityHotspot> = hotspots
        .iter()
        .filter(|h| h.severity == WarningSeverity::Caution)
        .collect();
    if let Some(worst) = caution_spots.first() {
        warnings.push(DiagnosticWarning {
            code: "DENSITY_CAUTION".into(),
            severity: WarningSeverity::Caution,
            message: format!(
                "Heavy stitch density: {:.0} penetrations/mm² at ({:.1}, {:.1}) mm ({} caution cells >= {:.0}/mm²).",
                worst.penetrations_per_mm2,
                worst.x,
                worst.y,
                caution_spots.len(),
                DENSITY_CAUTION_THRESHOLD
            ),
            location: Some(Point::new(worst.x, worst.y)),
            object_id: None,
        });
    }
}

fn check_hoop_overflow(
    hoop: &tambour_model::HoopSpec,
    bounds: BBox,
    stitches: &[tambour_model::CompiledStitch],
    total_stitches: usize,
) -> bool {
    if total_stitches == 0 {
        return false;
    }
    let tol = 0.5;
    if bounds.width() > hoop.width_mm + tol || bounds.height() > hoop.height_mm + tol {
        return true;
    }
    let hw = hoop.width_mm * 0.5 + tol;
    let hh = hoop.height_mm * 0.5 + tol;
    if bounds.min_x < -hw || bounds.max_x > hw || bounds.min_y < -hh || bounds.max_y > hh {
        return true;
    }
    if matches!(hoop.shape, HoopShape::Round | HoopShape::Oval) {
        let rx = (hoop.width_mm * 0.5 + tol).max(1.0);
        let ry = (hoop.height_mm * 0.5 + tol).max(1.0);
        for s in stitches {
            if s.op == StitchOp::Normal {
                let nx = s.x / rx;
                let ny = s.y / ry;
                if nx * nx + ny * ny > 1.0 + 1e-4 {
                    return true;
                }
            }
        }
    }
    false
}
