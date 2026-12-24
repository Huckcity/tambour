//! Compiled stitch plan IR, machine commands, density diagnostics, and multi-hoop tiles.

use serde::{Deserialize, Serialize};

use crate::{BBox, FabricType, HoopSpec, Point, ThreadColor};

/// Low-level embroidery machine operation at a needle coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum StitchOp {
    Normal,
    Jump,
    Trim,
    ColorChange { thread_index: usize },
    Stop,
    End,
}

/// One compiled needle coordinate in machine execution order.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CompiledStitch {
    pub x: f64,
    pub y: f64,
    pub op: StitchOp,
    #[serde(default)]
    pub object_index: Option<usize>,
    #[serde(default)]
    pub is_underlay: bool,
}

impl CompiledStitch {
    pub const fn normal(x: f64, y: f64, object_index: Option<usize>, is_underlay: bool) -> Self {
        Self {
            x,
            y,
            op: StitchOp::Normal,
            object_index,
            is_underlay,
        }
    }

    pub const fn jump(x: f64, y: f64, object_index: Option<usize>) -> Self {
        Self {
            x,
            y,
            op: StitchOp::Jump,
            object_index,
            is_underlay: false,
        }
    }

    pub const fn trim(x: f64, y: f64, object_index: Option<usize>) -> Self {
        Self {
            x,
            y,
            op: StitchOp::Trim,
            object_index,
            is_underlay: false,
        }
    }

    pub const fn color_change(x: f64, y: f64, thread_index: usize) -> Self {
        Self {
            x,
            y,
            op: StitchOp::ColorChange { thread_index },
            object_index: None,
            is_underlay: false,
        }
    }

    pub const fn end(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            op: StitchOp::End,
            object_index: None,
            is_underlay: false,
        }
    }

    pub const fn point(&self) -> Point {
        Point::new(self.x, self.y)
    }
}

/// Per-color-stop production summary used by UI sequence panel and PDF run sheets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorStopSummary {
    pub stop_index: usize,
    pub thread: ThreadColor,
    pub stitch_count: usize,
    pub trim_count: usize,
    pub thread_length_m: f64,
    pub start_stitch: usize,
    pub end_stitch: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningSeverity {
    Info,
    Caution,
    Danger,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DensityHotspot {
    pub x: f64,
    pub y: f64,
    pub penetrations_per_mm2: f32,
    pub severity: WarningSeverity,
}

/// 2D spatial grid of needle penetrations per mm² for real-time heatmap overlays.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DensityGrid {
    pub origin_x: f64,
    pub origin_y: f64,
    pub cell_mm: f64,
    pub cols: usize,
    pub rows: usize,
    pub values: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticWarning {
    pub code: String,
    pub severity: WarningSeverity,
    pub message: String,
    #[serde(default)]
    pub location: Option<Point>,
    #[serde(default)]
    pub object_id: Option<String>,
}

/// Quantitative metrics computed from a `CompiledPlan`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StitchMetrics {
    pub total_stitches: usize,
    pub jump_count: usize,
    pub trim_count: usize,
    pub color_changes: usize,
    pub bounds: BBox,
    pub width_mm: f64,
    pub height_mm: f64,
    pub total_thread_m: f64,
    pub estimated_minutes_800spm: f64,
    pub max_density_per_mm2: f32,
    pub exceeds_hoop: bool,
    pub exceeds_free_tier: bool,
}

/// Complete compiled machine embroidery plan ready for rendering, simulation, or binary export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledPlan {
    pub title: String,
    pub hoop: HoopSpec,
    pub fabric: FabricType,
    pub palette: Vec<ThreadColor>,
    pub stitches: Vec<CompiledStitch>,
    pub color_stops: Vec<ColorStopSummary>,
    pub warnings: Vec<DiagnosticWarning>,
    pub hotspots: Vec<DensityHotspot>,
    pub density_grid: DensityGrid,
    pub metrics: StitchMetrics,
}

impl CompiledPlan {
    pub fn empty(title: impl Into<String>, hoop: HoopSpec, fabric: FabricType) -> Self {
        Self {
            title: title.into(),
            hoop,
            fabric,
            palette: ThreadColor::default_palette(),
            stitches: Vec::new(),
            color_stops: Vec::new(),
            warnings: Vec::new(),
            hotspots: Vec::new(),
            density_grid: DensityGrid::default(),
            metrics: StitchMetrics::default(),
        }
    }
}

/// One hoop tile emitted by the Multi-Hoop Splitter for oversized designs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HoopTile {
    pub index: usize,
    pub label: String,
    pub row: usize,
    pub col: usize,
    pub offset_x: f64,
    pub offset_y: f64,
    pub registration_marks: Vec<Point>,
    pub hoop: HoopSpec,
    pub plan: CompiledPlan,
}
