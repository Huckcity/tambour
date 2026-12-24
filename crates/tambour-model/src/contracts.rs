//! Frozen cross-subsystem contracts, format enums, free-tier gates, and error types.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{CompiledPlan, FabricType, HoopSpec, HoopTile, TambourDocument, ThreadBrand};

/// Free tier export cap: standard 4×4" starter hoop and 5,000 stitches.
pub const FREE_TIER_MAX_STITCHES: usize = 5_000;
pub const FREE_TIER_MAX_HOOP_MM: f64 = 100.5;

/// Supported machine embroidery, vector, image, and production formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineFormat {
    Dst,
    Pes,
    Jef,
    Exp,
    Vp3,
    Svg,
    Png,
    Pdf,
    Tmb,
}

impl MachineFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Dst => "dst",
            Self::Pes => "pes",
            Self::Jef => "jef",
            Self::Exp => "exp",
            Self::Vp3 => "vp3",
            Self::Svg => "svg",
            Self::Png => "png",
            Self::Pdf => "pdf",
            Self::Tmb => "tmb",
        }
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase()
            .as_str()
        {
            "dst" => Some(Self::Dst),
            "pes" => Some(Self::Pes),
            "jef" => Some(Self::Jef),
            "exp" => Some(Self::Exp),
            "vp3" => Some(Self::Vp3),
            "svg" => Some(Self::Svg),
            "png" => Some(Self::Png),
            "pdf" => Some(Self::Pdf),
            "tmb" => Some(Self::Tmb),
            _ => None,
        }
    }

    pub fn is_machine_binary(self) -> bool {
        matches!(
            self,
            Self::Dst | Self::Pes | Self::Jef | Self::Exp | Self::Vp3
        )
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Dst => "Tajima (.DST)",
            Self::Pes => "Brother / Babylock (.PES)",
            Self::Jef => "Janome (.JEF)",
            Self::Exp => "Melco / Bernina (.EXP)",
            Self::Vp3 => "Husqvarna Viking / Pfaff (.VP3)",
            Self::Svg => "Scalable Vector (.SVG)",
            Self::Png => "3D Thread Render (.PNG)",
            Self::Pdf => "Operator Run Sheet (.PDF)",
            Self::Tmb => "Tambour Project (.TMB)",
        }
    }
}

/// Options controlling raster/vector auto-digitizing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoDigitizeOptions {
    pub max_colors: usize,
    pub target_width_mm: f64,
    pub brand: ThreadBrand,
    pub remove_background: bool,
    pub min_region_area_mm2: f64,
    pub smoothing: f64,
    pub fabric: FabricType,
    pub satin_max_width_mm: f64,
    pub include_outline: bool,
}

impl Default for AutoDigitizeOptions {
    fn default() -> Self {
        Self {
            max_colors: 6,
            target_width_mm: 85.0,
            brand: ThreadBrand::MadeiraRayon40,
            remove_background: true,
            min_region_area_mm2: 3.5,
            smoothing: 0.75,
            fabric: FabricType::RawLinen,
            satin_max_width_mm: 5.5,
            include_outline: false,
        }
    }
}

/// Metadata describing one built-in true stitch-path font.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FontInfo {
    pub id: String,
    pub name: String,
    pub category: String,
    pub min_height_mm: f64,
    pub max_height_mm: f64,
    pub recommended_stitch: String,
    pub description: String,
}

/// Metadata describing one built-in parametric motif or decorative frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotifInfo {
    pub id: String,
    pub name: String,
    pub category: String,
    pub default_size_mm: f64,
}

/// Metadata describing a built-in showcase project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShowcaseEntry {
    pub slug: String,
    pub title: String,
    pub category: String,
    pub milestone: String,
    pub summary: String,
    pub free_tier: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenceTier {
    #[default]
    Free,
    Studio,
    Shop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LicencePayload {
    pub v: u32,
    pub p: String,
    pub k: String,
    pub seats: u32,
    pub id: String,
    #[serde(default)]
    pub e: String,
    #[serde(default)]
    pub h: String,
    pub iat: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LicenceStatus {
    pub licensed: bool,
    pub tier: LicenceTier,
    pub seats: u32,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub licensed_to: String,
    #[serde(default)]
    pub issued: String,
    #[serde(default)]
    pub reason: String,
}

impl Default for LicenceStatus {
    fn default() -> Self {
        Self {
            licensed: false,
            tier: LicenceTier::Free,
            seats: 1,
            id: String::new(),
            licensed_to: String::new(),
            issued: String::new(),
            reason: String::new(),
        }
    }
}

/// Actions gated by the Studio/Shop licence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GatedAction {
    MachineExport {
        stitch_count: usize,
        width_mm: u32,
        height_mm: u32,
    },
    AutoDigitizeExport,
    MultiHoopSplit,
    PdfRunSheet,
    BatchCli,
}

/// Unified error type across Tambour crates.
#[derive(Debug, Error)]
pub enum TambourError {
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("Format error ({format}): {message}")]
    Format { format: String, message: String },
    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),
    #[error("Licence required: {0}")]
    LicenceRequired(String),
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type TambourResult<T> = Result<T, TambourError>;

/// Contract implemented by `tambour-engine`.
pub trait StitchCompiler {
    fn compile_document(&self, doc: &TambourDocument) -> TambourResult<CompiledPlan>;
    fn optimize_sequence(&self, doc: &TambourDocument) -> TambourDocument;
    fn split_multi_hoop(
        &self,
        plan: &CompiledPlan,
        target_hoop: &HoopSpec,
        overlap_mm: f64,
    ) -> TambourResult<Vec<HoopTile>>;
}

/// Contract implemented by `tambour-formats`.
pub trait FormatCodec {
    fn decode_machine(&self, format: MachineFormat, bytes: &[u8]) -> TambourResult<CompiledPlan>;
    fn encode_machine(&self, format: MachineFormat, plan: &CompiledPlan) -> TambourResult<Vec<u8>>;
    fn render_preview_png(
        &self,
        plan: &CompiledPlan,
        width_px: u32,
        height_px: u32,
    ) -> TambourResult<Vec<u8>>;
    fn render_operator_pdf(&self, plan: &CompiledPlan) -> TambourResult<Vec<u8>>;
}
