//! Thread brands, color swatches, fabric presets, and embroidery hoops.

use serde::{Deserialize, Serialize};

use crate::UnderlayKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreadBrand {
    #[default]
    MadeiraRayon40,
    BrotherEmbroidery,
    SulkyRayon,
    IsacordPoly,
    DmcCotton,
    Gutermann,
    Custom,
}

impl ThreadBrand {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::MadeiraRayon40 => "Madeira Rayon 40",
            Self::BrotherEmbroidery => "Brother Embroidery",
            Self::SulkyRayon => "Sulky Rayon 40",
            Self::IsacordPoly => "Isacord Poly 40",
            Self::DmcCotton => "DMC Cotton",
            Self::Gutermann => "Gütermann Rayon",
            Self::Custom => "Custom Thread",
        }
    }
}

/// One physical embroidery thread spool in a project's palette.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThreadColor {
    pub id: String,
    pub brand: ThreadBrand,
    pub code: String,
    pub name: String,
    pub hex: String,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// Thread weight (typically 40wt standard, 60wt micro, 30wt heavy).
    #[serde(default = "default_weight")]
    pub weight: u8,
    /// Specular glossiness from 0.0 (matte cotton) to 1.0 (metallic/rayon).
    #[serde(default = "default_sheen")]
    pub sheen: f32,
}

fn default_weight() -> u8 {
    40
}

fn default_sheen() -> f32 {
    0.82
}

impl ThreadColor {
    pub fn new(
        id: impl Into<String>,
        brand: ThreadBrand,
        code: impl Into<String>,
        name: impl Into<String>,
        r: u8,
        g: u8,
        b: u8,
    ) -> Self {
        let sheen = match brand {
            ThreadBrand::DmcCotton => 0.35,
            ThreadBrand::IsacordPoly => 0.74,
            ThreadBrand::MadeiraRayon40 | ThreadBrand::SulkyRayon | ThreadBrand::Gutermann => 0.86,
            ThreadBrand::BrotherEmbroidery | ThreadBrand::Custom => 0.80,
        };
        Self {
            id: id.into(),
            brand,
            code: code.into(),
            name: name.into(),
            hex: format!("#{r:02X}{g:02X}{b:02X}"),
            r,
            g,
            b,
            weight: 40,
            sheen,
        }
    }

    pub fn from_rgb(id: impl Into<String>, name: impl Into<String>, r: u8, g: u8, b: u8) -> Self {
        Self::new(id, ThreadBrand::Custom, "CUSTOM", name, r, g, b)
    }

    pub fn default_palette() -> Vec<Self> {
        vec![
            Self::new(
                "t_navy",
                ThreadBrand::MadeiraRayon40,
                "1043",
                "Midnight Navy",
                27,
                42,
                74,
            ),
            Self::new(
                "t_gold",
                ThreadBrand::MadeiraRayon40,
                "1070",
                "Raw Brass Gold",
                212,
                155,
                66,
            ),
            Self::new(
                "t_crimson",
                ThreadBrand::MadeiraRayon40,
                "1147",
                "Atelier Crimson",
                176,
                50,
                39,
            ),
            Self::new(
                "t_forest",
                ThreadBrand::MadeiraRayon40,
                "1370",
                "Pine Forest",
                46,
                111,
                78,
            ),
            Self::new(
                "t_ivory",
                ThreadBrand::MadeiraRayon40,
                "1002",
                "Warm Ivory",
                243,
                238,
                224,
            ),
            Self::new(
                "t_espresso",
                ThreadBrand::MadeiraRayon40,
                "1129",
                "Dark Espresso",
                58,
                39,
                31,
            ),
            Self::new(
                "t_lavender",
                ThreadBrand::MadeiraRayon40,
                "1112",
                "Provençal Lavender",
                132,
                102,
                168,
            ),
            Self::new(
                "t_slate",
                ThreadBrand::MadeiraRayon40,
                "1011",
                "Storm Slate",
                94,
                114,
                134,
            ),
            Self::new(
                "t_ochre",
                ThreadBrand::MadeiraRayon40,
                "1137",
                "Honey Ochre",
                219,
                149,
                43,
            ),
            Self::new(
                "t_coral",
                ThreadBrand::MadeiraRayon40,
                "1039",
                "Koi Vermilion",
                214,
                77,
                50,
            ),
            Self::new(
                "t_sage",
                ThreadBrand::MadeiraRayon40,
                "1250",
                "Botanical Sage",
                118,
                148,
                112,
            ),
            Self::new(
                "t_charcoal",
                ThreadBrand::MadeiraRayon40,
                "1000",
                "Obsidian Black",
                24,
                26,
                31,
            ),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FabricType {
    #[default]
    RawLinen,
    IndigoDenim,
    CreamFelt,
    BlackPique,
    DuckCanvas,
    DarkVelvet,
    CottonTwill,
    TerryTowel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FabricPreset {
    pub fabric: FabricType,
    pub name: String,
    pub bg_hex: String,
    pub weave_hex: String,
    pub recommended_pull_comp_mm: f64,
    pub recommended_density_mm: f64,
    pub recommended_underlay: UnderlayKind,
    pub stabilizer_note: String,
}

impl FabricType {
    pub fn preset(self) -> FabricPreset {
        match self {
            Self::RawLinen => FabricPreset {
                fabric: self,
                name: "Raw Linen".into(),
                bg_hex: "#EFE7D6".into(),
                weave_hex: "#DFD3BC".into(),
                recommended_pull_comp_mm: 0.20,
                recommended_density_mm: 0.42,
                recommended_underlay: UnderlayKind::EdgeRun,
                stabilizer_note: "Medium tear-away or fusible woven interfacing".into(),
            },
            Self::IndigoDenim => FabricPreset {
                fabric: self,
                name: "Indigo Denim".into(),
                bg_hex: "#29384D".into(),
                weave_hex: "#364A66".into(),
                recommended_pull_comp_mm: 0.18,
                recommended_density_mm: 0.40,
                recommended_underlay: UnderlayKind::EdgeRun,
                stabilizer_note: "Medium tear-away; 75/11 sharp needle".into(),
            },
            Self::CreamFelt => FabricPreset {
                fabric: self,
                name: "Wool Felt".into(),
                bg_hex: "#F2ECE0".into(),
                weave_hex: "#E2D9C8".into(),
                recommended_pull_comp_mm: 0.25,
                recommended_density_mm: 0.40,
                recommended_underlay: UnderlayKind::ZigZag,
                stabilizer_note: "Medium tear-away; optional water-soluble topping".into(),
            },
            Self::BlackPique => FabricPreset {
                fabric: self,
                name: "Black Pique Polo".into(),
                bg_hex: "#1E2229".into(),
                weave_hex: "#2B303A".into(),
                recommended_pull_comp_mm: 0.35,
                recommended_density_mm: 0.44,
                recommended_underlay: UnderlayKind::DoubleZigZag,
                stabilizer_note: "No-show mesh cut-away + water-soluble top film; 75/11 ballpoint"
                    .into(),
            },
            Self::DuckCanvas => FabricPreset {
                fabric: self,
                name: "Duck Canvas".into(),
                bg_hex: "#DDD3BE".into(),
                weave_hex: "#C8BBA2".into(),
                recommended_pull_comp_mm: 0.15,
                recommended_density_mm: 0.40,
                recommended_underlay: UnderlayKind::CenterRun,
                stabilizer_note: "Medium tear-away; 80/12 sharp needle".into(),
            },
            Self::DarkVelvet => FabricPreset {
                fabric: self,
                name: "Midnight Velvet".into(),
                bg_hex: "#1B1A24".into(),
                weave_hex: "#292738".into(),
                recommended_pull_comp_mm: 0.30,
                recommended_density_mm: 0.38,
                recommended_underlay: UnderlayKind::Tatami,
                stabilizer_note: "Cut-away backing + heavy water-soluble topping".into(),
            },
            Self::CottonTwill => FabricPreset {
                fabric: self,
                name: "Patch Twill".into(),
                bg_hex: "#EAE5D8".into(),
                weave_hex: "#D6CFC0".into(),
                recommended_pull_comp_mm: 0.15,
                recommended_density_mm: 0.38,
                recommended_underlay: UnderlayKind::EdgeRun,
                stabilizer_note: "Heavy cutaway or badge film for clean merrowed edges".into(),
            },
            Self::TerryTowel => FabricPreset {
                fabric: self,
                name: "Terry Towel".into(),
                bg_hex: "#F4F1EA".into(),
                weave_hex: "#DDD8CC".into(),
                recommended_pull_comp_mm: 0.35,
                recommended_density_mm: 0.38,
                recommended_underlay: UnderlayKind::Tatami,
                stabilizer_note: "Tear-away backing + heavy water-soluble topping to tame loops"
                    .into(),
            },
        }
    }

    pub fn all_presets() -> Vec<FabricPreset> {
        [
            Self::RawLinen,
            Self::IndigoDenim,
            Self::CreamFelt,
            Self::BlackPique,
            Self::DuckCanvas,
            Self::DarkVelvet,
            Self::CottonTwill,
            Self::TerryTowel,
        ]
        .into_iter()
        .map(Self::preset)
        .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoopShape {
    #[default]
    RoundedRect,
    Rectangle,
    Round,
    Oval,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HoopSpec {
    pub id: String,
    pub name: String,
    pub brand: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub corner_radius_mm: f64,
    pub shape: HoopShape,
}

impl Default for HoopSpec {
    fn default() -> Self {
        Self::hoop_100x100()
    }
}

impl HoopSpec {
    pub fn hoop_100x100() -> Self {
        Self {
            id: "100x100".into(),
            name: "100 × 100 mm (4×4\")".into(),
            brand: "Brother / Universal".into(),
            width_mm: 100.0,
            height_mm: 100.0,
            corner_radius_mm: 12.0,
            shape: HoopShape::RoundedRect,
        }
    }

    pub fn hoop_130x180() -> Self {
        Self {
            id: "130x180".into(),
            name: "130 × 180 mm (5×7\")".into(),
            brand: "Brother / Babylock".into(),
            width_mm: 130.0,
            height_mm: 180.0,
            corner_radius_mm: 16.0,
            shape: HoopShape::RoundedRect,
        }
    }

    pub fn hoop_150_round() -> Self {
        Self {
            id: "150_round".into(),
            name: "150 mm Round Tambour".into(),
            brand: "Beechwood / Display".into(),
            width_mm: 150.0,
            height_mm: 150.0,
            corner_radius_mm: 75.0,
            shape: HoopShape::Round,
        }
    }

    pub fn hoop_160x260() -> Self {
        Self {
            id: "160x260".into(),
            name: "160 × 260 mm (6×10\")".into(),
            brand: "Brother / Janome".into(),
            width_mm: 160.0,
            height_mm: 260.0,
            corner_radius_mm: 18.0,
            shape: HoopShape::RoundedRect,
        }
    }

    pub fn hoop_200x200() -> Self {
        Self {
            id: "200x200".into(),
            name: "200 × 200 mm (8×8\")".into(),
            brand: "Janome / Bernina".into(),
            width_mm: 200.0,
            height_mm: 200.0,
            corner_radius_mm: 16.0,
            shape: HoopShape::RoundedRect,
        }
    }

    pub fn hoop_360x260() -> Self {
        Self {
            id: "360x260".into(),
            name: "360 × 260 mm (Jacket Back)".into(),
            brand: "Tajima / Commercial".into(),
            width_mm: 360.0,
            height_mm: 260.0,
            corner_radius_mm: 20.0,
            shape: HoopShape::RoundedRect,
        }
    }

    pub fn standard_hoops() -> Vec<Self> {
        vec![
            Self::hoop_100x100(),
            Self::hoop_130x180(),
            Self::hoop_150_round(),
            Self::hoop_160x260(),
            Self::hoop_200x200(),
            Self::hoop_360x260(),
        ]
    }
}
