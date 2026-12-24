//! Tambour `.tmb` embroidery document schema, stitch parameters, and object geometry.

use serde::{Deserialize, Serialize};

use crate::{BBox, BezierPath, FabricType, HoopSpec, Point, SatinRail, ThreadColor};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnderlayKind {
    #[default]
    None,
    CenterRun,
    EdgeRun,
    ZigZag,
    DoubleZigZag,
    Tatami,
    Contour,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillPattern {
    #[default]
    TatamiStandard,
    TatamiBrick,
    Wave,
    Contour,
    Ripple,
    CrossStitch,
    Stipple,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStyle {
    #[default]
    Single,
    TripleBean,
    Backstitch,
    StemStitch,
    SatinBorder,
    MotifRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextStitchMode {
    #[default]
    Satin,
    Running,
    TripleBean,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TextEnvelope {
    #[default]
    Straight,
    ArcUp {
        radius_mm: f64,
    },
    ArcDown {
        radius_mm: f64,
    },
    Circle {
        radius_mm: f64,
    },
    Wave {
        amplitude_mm: f64,
        cycles: f64,
    },
    Pennant {
        taper: f64,
    },
}

/// Complete parametric stitch settings carried by every stitch object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StitchParams {
    /// Row spacing in millimeters (smaller = denser; typical 0.38–0.45 mm).
    pub density_mm: f64,
    /// Target individual stitch length in millimeters (typical 2.5–4.0 mm).
    pub stitch_length_mm: f64,
    /// Minimum allowed stitch length before filtering/thinning (mm).
    pub min_stitch_mm: f64,
    /// Maximum allowed single needle jump before auto-splitting (mm).
    pub max_stitch_mm: f64,
    /// Fill stitch direction angle in degrees (`0.0` = horizontal).
    pub angle_deg: f64,
    /// Pull compensation expansion perpendicular to stitch direction (mm).
    pub pull_comp_mm: f64,
    /// Underlay passes compiled beneath the top stitching.
    #[serde(default)]
    pub underlay: Vec<UnderlayKind>,
    /// Auto-split satin stitches wider than this threshold (mm; 0 disables).
    pub auto_split_mm: f64,
    /// Shorten alternating satin stitches around tight inner bends.
    pub short_stitch_corners: bool,
    /// Emit tie-in and tie-off lock micro-stitches at start/end of runs.
    pub lock_stitches: bool,
    /// Emit an explicit machine trim command after this object.
    pub trim_after: bool,
    /// Stagger fraction (`0.25`, `0.33`, `0.50`) for tatami needle drops.
    pub stagger_offset: f64,
    /// Wave fill amplitude (mm).
    pub wave_amplitude_mm: f64,
    /// Wave fill period (mm).
    pub wave_period_mm: f64,
    /// Optional motif identifier for `RunStyle::MotifRun`.
    #[serde(default)]
    pub motif_id: Option<String>,
}

impl Default for StitchParams {
    fn default() -> Self {
        Self {
            density_mm: 0.42,
            stitch_length_mm: 3.5,
            min_stitch_mm: 0.4,
            max_stitch_mm: 12.0,
            angle_deg: 0.0,
            pull_comp_mm: 0.20,
            underlay: vec![UnderlayKind::EdgeRun],
            auto_split_mm: 7.5,
            short_stitch_corners: true,
            lock_stitches: true,
            trim_after: true,
            stagger_offset: 0.33,
            wave_amplitude_mm: 2.2,
            wave_period_mm: 14.0,
            motif_id: None,
        }
    }
}

impl StitchParams {
    pub fn satin_default() -> Self {
        Self {
            density_mm: 0.40,
            stitch_length_mm: 3.0,
            underlay: vec![UnderlayKind::CenterRun, UnderlayKind::ZigZag],
            auto_split_mm: 7.5,
            ..Self::default()
        }
    }

    pub fn fill_default(angle_deg: f64) -> Self {
        Self {
            density_mm: 0.44,
            stitch_length_mm: 3.6,
            angle_deg,
            underlay: vec![UnderlayKind::EdgeRun, UnderlayKind::Tatami],
            ..Self::default()
        }
    }

    pub fn run_default() -> Self {
        Self {
            density_mm: 0.45,
            stitch_length_mm: 2.5,
            pull_comp_mm: 0.0,
            underlay: Vec::new(),
            ..Self::default()
        }
    }
}

/// Parametric geometry stored inside a `StitchObject`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ObjectGeometry {
    Run {
        path: BezierPath,
        style: RunStyle,
        /// Width used for `SatinBorder` or `StemStitch` / `MotifRun` (mm).
        #[serde(default = "default_run_width")]
        width_mm: f64,
    },
    Satin {
        rail: SatinRail,
    },
    Fill {
        outer: BezierPath,
        #[serde(default)]
        holes: Vec<BezierPath>,
        pattern: FillPattern,
    },
    Text {
        text: String,
        font_id: String,
        height_mm: f64,
        #[serde(default = "default_letter_spacing")]
        letter_spacing_mm: f64,
        #[serde(default)]
        envelope: TextEnvelope,
        origin: Point,
        #[serde(default)]
        rotation_deg: f64,
        #[serde(default)]
        stitch_mode: TextStitchMode,
    },
    Motif {
        motif_id: String,
        origin: Point,
        #[serde(default = "default_scale")]
        scale: f64,
        #[serde(default)]
        rotation_deg: f64,
    },
    RawStitches {
        points: Vec<Point>,
    },
}

fn default_run_width() -> f64 {
    2.4
}

fn default_letter_spacing() -> f64 {
    1.2
}

fn default_scale() -> f64 {
    1.0
}

impl ObjectGeometry {
    pub fn approx_bounds(&self) -> BBox {
        match self {
            Self::Run { path, width_mm, .. } => path.bounds().expand(*width_mm * 0.5),
            Self::Satin { rail } => rail.bounds(),
            Self::Fill { outer, .. } => outer.bounds(),
            Self::Text {
                text,
                height_mm,
                letter_spacing_mm,
                origin,
                ..
            } => {
                let n = text.chars().count().max(1) as f64;
                let w = n * (height_mm * 0.68 + letter_spacing_mm);
                let hw = w * 0.55;
                let hh = height_mm * 0.75;
                BBox::new(origin.x - hw, origin.y - hh, origin.x + hw, origin.y + hh)
            }
            Self::Motif { origin, scale, .. } => {
                let r = 14.0 * scale.abs().max(0.1);
                BBox::new(origin.x - r, origin.y - r, origin.x + r, origin.y + r)
            }
            Self::RawStitches { points } => BBox::from_points(points),
        }
    }
}

/// One design layer/object in stitch sequence order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StitchObject {
    pub id: String,
    pub name: String,
    pub thread_id: String,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub group: Option<String>,
    pub geometry: ObjectGeometry,
    #[serde(default)]
    pub params: StitchParams,
}

fn default_true() -> bool {
    true
}

/// Optional reference artwork placed behind the fabric for manual tracing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackgroundRef {
    pub name: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub opacity: f32,
}

/// Root `.tmb` Tambour project file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TambourDocument {
    pub version: u32,
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub hoop: HoopSpec,
    #[serde(default)]
    pub fabric: FabricType,
    #[serde(default = "ThreadColor::default_palette")]
    pub palette: Vec<ThreadColor>,
    #[serde(default)]
    pub objects: Vec<StitchObject>,
    #[serde(default)]
    pub background: Option<BackgroundRef>,
}

impl Default for TambourDocument {
    fn default() -> Self {
        Self::new("untitled", "Untitled Embroidery")
    }
}

impl TambourDocument {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            version: 1,
            id: id.into(),
            title: title.into(),
            author: String::new(),
            notes: String::new(),
            hoop: HoopSpec::hoop_100x100(),
            fabric: FabricType::RawLinen,
            palette: ThreadColor::default_palette(),
            objects: Vec::new(),
            background: None,
        }
    }

    pub fn thread_by_id(&self, id: &str) -> Option<&ThreadColor> {
        self.palette.iter().find(|t| t.id == id)
    }

    pub fn ensure_thread(&mut self, color: ThreadColor) -> String {
        if let Some(existing) = self.palette.iter().find(|t| t.id == color.id) {
            return existing.id.clone();
        }
        let id = color.id.clone();
        self.palette.push(color);
        id
    }

    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}
