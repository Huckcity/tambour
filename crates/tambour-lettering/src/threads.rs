//! Authentic embroidery thread brand catalogs and perceptual CIELAB matching.
//!
//! Includes 48 curated real-world thread shades for each of the 6 major brands:
//! Madeira Rayon 40, Brother Embroidery, Sulky Rayon 40, Isacord Poly 40,
//! DMC Cotton (matte sheen 0.35), and Gütermann Rayon 40.

use tambour_model::{ThreadBrand, ThreadColor};

struct SwatchDef {
    code: &'static str,
    name: &'static str,
    r: u8,
    g: u8,
    b: u8,
}

const fn sw(code: &'static str, name: &'static str, r: u8, g: u8, b: u8) -> SwatchDef {
    SwatchDef {
        code,
        name,
        r,
        g,
        b,
    }
}

const MADEIRA_RAYON_40: &[SwatchDef] = &[
    sw("1000", "Obsidian Black", 24, 26, 31),
    sw("1001", "Pure Snow White", 252, 251, 248),
    sw("1002", "Warm Ivory", 243, 238, 224),
    sw("1003", "Super White", 246, 248, 250),
    sw("1005", "Bright White", 250, 249, 244),
    sw("1011", "Storm Slate", 94, 114, 134),
    sw("1012", "Silver Cloud", 190, 196, 202),
    sw("1018", "Pewter Gray", 126, 130, 136),
    sw("1022", "Buttercup Yellow", 247, 221, 92),
    sw("1023", "Lemon Zest", 244, 214, 48),
    sw("1025", "Marigold Gold", 240, 178, 42),
    sw("1033", "Deep Provençal Violet", 91, 62, 130),
    sw("1039", "Koi Vermilion", 214, 77, 50),
    sw("1040", "Charcoal Ash", 62, 65, 72),
    sw("1042", "Admiral Blue", 34, 66, 122),
    sw("1043", "Midnight Navy", 27, 42, 74),
    sw("1044", "Royal Cobalt", 40, 82, 166),
    sw("1045", "Deep Ocean", 20, 96, 118),
    sw("1051", "Emerald Meadow", 34, 138, 86),
    sw("1055", "Warm Camel", 191, 146, 98),
    sw("1058", "Chestnut Bark", 112, 68, 44),
    sw("1065", "Autumn Pumpkin", 224, 110, 42),
    sw("1070", "Raw Brass Gold", 212, 155, 66),
    sw("1076", "Imperial Purple", 104, 48, 128),
    sw("1082", "Unbleached Linen", 222, 206, 178),
    sw("1095", "Alpine Sky Blue", 108, 166, 205),
    sw("1101", "Cornflower Blue", 84, 128, 186),
    sw("1112", "Provençal Lavender", 132, 102, 168),
    sw("1115", "Blush Rose", 232, 166, 180),
    sw("1120", "Dusty Mauve", 174, 118, 136),
    sw("1129", "Dark Espresso", 58, 39, 31),
    sw("1134", "Warm Sand", 208, 184, 146),
    sw("1137", "Honey Ochre", 219, 149, 43),
    sw("1146", "Scarlet Poppy", 204, 42, 42),
    sw("1147", "Atelier Crimson", 176, 50, 39),
    sw("1169", "Claret Burgundy", 122, 32, 46),
    sw("1177", "Olive Grove", 116, 126, 62),
    sw("1181", "Russet Fox", 178, 72, 38),
    sw("1192", "Fuchsia Berry", 196, 46, 118),
    sw("1202", "Mist Blue", 168, 202, 224),
    sw("1228", "Apricot Coral", 238, 132, 98),
    sw("1250", "Botanical Sage", 118, 148, 112),
    sw("1256", "Wisteria Lilac", 178, 154, 204),
    sw("1263", "Burnished Copper", 172, 94, 52),
    sw("1293", "Lagoon Teal", 44, 146, 148),
    sw("1306", "Chartreuse Leaf", 164, 188, 74),
    sw("1370", "Pine Forest", 46, 111, 78),
    sw("1389", "Deep Evergreen", 28, 74, 54),
];

const BROTHER_EMBROIDERY: &[SwatchDef] = &[
    sw("001", "White", 250, 250, 247),
    sw("005", "Silver", 192, 196, 202),
    sw("007", "Prussian Blue", 34, 62, 108),
    sw("010", "Cream Brown", 218, 198, 166),
    sw("017", "Light Blue", 142, 190, 226),
    sw("019", "Sky Blue", 96, 162, 212),
    sw("027", "Fresh Green", 86, 174, 96),
    sw("029", "Turquoise", 52, 168, 174),
    sw("030", "Vermilion", 220, 74, 48),
    sw("058", "Dark Brown", 68, 44, 34),
    sw("070", "Cornflower Blue", 78, 116, 182),
    sw("079", "Salmon Pink", 238, 138, 122),
    sw("085", "Pink", 236, 168, 188),
    sw("086", "Deep Rose", 196, 74, 112),
    sw("107", "Dark Fuchsia", 168, 42, 96),
    sw("124", "Flesh Pink", 242, 202, 178),
    sw("126", "Pumpkin", 226, 116, 44),
    sw("202", "Lemon Yellow", 246, 226, 84),
    sw("205", "Yellow", 245, 204, 42),
    sw("206", "Harvest Gold", 218, 158, 46),
    sw("208", "Orange", 236, 126, 36),
    sw("209", "Tangerine", 232, 98, 44),
    sw("214", "Deep Gold", 196, 140, 48),
    sw("307", "Linen", 234, 224, 202),
    sw("323", "Light Brown", 168, 118, 76),
    sw("328", "Brass", 184, 140, 62),
    sw("330", "Russet Brown", 148, 72, 46),
    sw("333", "Amber Red", 174, 62, 42),
    sw("337", "Reddish Brown", 122, 56, 38),
    sw("348", "Khaki", 168, 156, 116),
    sw("399", "Warm Gray", 142, 138, 132),
    sw("405", "Blue", 36, 86, 168),
    sw("406", "Ultramarine", 26, 50, 114),
    sw("415", "Peacock Blue", 28, 108, 126),
    sw("502", "Mint Green", 144, 198, 166),
    sw("507", "Emerald Green", 34, 136, 82),
    sw("509", "Leaf Green", 94, 152, 74),
    sw("513", "Lime Green", 158, 194, 66),
    sw("515", "Moss Green", 98, 122, 72),
    sw("517", "Dark Olive", 72, 86, 52),
    sw("534", "Forest Green", 38, 92, 62),
    sw("607", "Wisteria Violet", 154, 126, 184),
    sw("612", "Lilac", 184, 152, 204),
    sw("613", "Violet", 118, 76, 154),
    sw("614", "Purple", 88, 44, 118),
    sw("707", "Dark Gray", 78, 82, 88),
    sw("800", "Red", 196, 38, 42),
    sw("807", "Crimson", 156, 34, 46),
    sw("900", "Black", 24, 24, 28),
];

const SULKY_RAYON: &[SwatchDef] = &[
    sw("1001", "Bright White", 252, 252, 250),
    sw("1002", "Soft White", 244, 240, 228),
    sw("1005", "Black", 22, 24, 28),
    sw("1011", "Charcoal Gray", 74, 78, 84),
    sw("1019", "Peach Blossom", 242, 180, 152),
    sw("1023", "True Yellow", 246, 214, 52),
    sw("1024", "Goldenrod", 228, 166, 46),
    sw("1028", "Dark Navy", 24, 38, 72),
    sw("1039", "True Red", 204, 40, 44),
    sw("1043", "Medium Navy", 34, 56, 102),
    sw("1044", "Royal Blue", 38, 84, 170),
    sw("1046", "Teal Green", 32, 122, 124),
    sw("1049", "Forest Green", 36, 94, 62),
    sw("1051", "Christmas Green", 32, 134, 76),
    sw("1055", "Tawny Tan", 188, 144, 98),
    sw("1058", "Dark Brown", 68, 44, 34),
    sw("1061", "Warm Ivory", 242, 234, 214),
    sw("1065", "Pumpkin Pie", 222, 108, 42),
    sw("1071", "Off White", 238, 232, 216),
    sw("1076", "Royal Purple", 98, 48, 126),
    sw("1082", "Ecru Linen", 220, 204, 174),
    sw("1115", "Pastel Pink", 238, 176, 192),
    sw("1124", "Sunburst Yellow", 248, 224, 92),
    sw("1128", "Dark Chocolate", 54, 36, 28),
    sw("1147", "Christmas Red", 178, 38, 42),
    sw("1169", "Deep Wine", 118, 30, 48),
    sw("1177", "Avocado", 112, 128, 62),
    sw("1181", "Autumn Rust", 176, 74, 40),
    sw("1184", "Orange Flame", 232, 92, 42),
    sw("1192", "Fuchsia", 194, 48, 118),
    sw("1202", "Baby Blue", 152, 196, 226),
    sw("1218", "Silver Gray", 186, 192, 198),
    sw("1220", "Pewter", 122, 128, 136),
    sw("1228", "Deep Coral", 226, 98, 76),
    sw("1234", "Meadow Sage", 122, 152, 114),
    sw("1256", "Deep Violet", 84, 54, 124),
    sw("1263", "Copper Kettle", 172, 96, 54),
    sw("1289", "Slate Blue", 92, 114, 138),
    sw("1304", "Sweet Lavender", 146, 116, 178),
    sw("1312", "Periwinkle", 112, 132, 192),
    sw("1320", "Antique Gold", 206, 152, 64),
    sw("1334", "Moss Olive", 86, 102, 58),
    sw("1505", "Turquoise Sky", 68, 174, 192),
    sw("1510", "Lime Zest", 162, 196, 68),
    sw("1528", "Burgundy Velvet", 104, 26, 40),
    sw("1533", "Rosewood", 166, 86, 96),
    sw("1549", "Soft Teal", 88, 162, 158),
    sw("1808", "Warm Taupe", 156, 140, 122),
];

const ISACORD_POLY: &[SwatchDef] = &[
    sw("0010", "Silky White", 248, 246, 240),
    sw("0015", "Optic White", 253, 253, 252),
    sw("0020", "Jet Black", 24, 25, 29),
    sw("0101", "Eggshell", 240, 232, 214),
    sw("0108", "Cobblestone", 176, 172, 162),
    sw("0131", "Smoke Gray", 122, 126, 132),
    sw("0142", "Sterling", 192, 196, 202),
    sw("0150", "Mystik Gray", 78, 82, 90),
    sw("0520", "Daffodil", 246, 220, 68),
    sw("0600", "Citrus Yellow", 242, 198, 42),
    sw("0704", "Raw Gold", 214, 156, 58),
    sw("0811", "Candlelight", 246, 228, 158),
    sw("0932", "Russet Rust", 176, 76, 42),
    sw("0941", "Golden Tan", 194, 152, 96),
    sw("1102", "Pumpkin", 224, 112, 42),
    sw("1114", "Warm Ochre", 216, 146, 46),
    sw("1300", "Tangerine", 234, 96, 44),
    sw("1342", "Mahogany", 118, 56, 38),
    sw("1362", "Espresso Roast", 62, 42, 32),
    sw("1514", "Apricot", 240, 166, 128),
    sw("1703", "Poppy Red", 216, 62, 46),
    sw("1800", "Wild Fire", 198, 42, 44),
    sw("1902", "Poinsettia", 178, 38, 44),
    sw("1904", "Cardinal", 156, 34, 44),
    sw("2115", "Candy Pink", 238, 168, 186),
    sw("2220", "Bordeaux", 116, 32, 48),
    sw("2520", "Garden Rose", 196, 74, 114),
    sw("2762", "Berry Fuchsia", 176, 44, 108),
    sw("2810", "Orchid", 178, 132, 186),
    sw("2900", "Deep Purple", 92, 46, 124),
    sw("3040", "Lavender Mist", 142, 114, 176),
    sw("3114", "Periwinkle", 108, 128, 188),
    sw("3344", "Midnight Navy", 26, 42, 76),
    sw("3522", "Royal Blue", 38, 82, 166),
    sw("3544", "Sapphire", 32, 62, 126),
    sw("3600", "Norse Blue", 76, 124, 184),
    sw("3732", "Glacier Blue", 154, 198, 226),
    sw("3810", "Storm Slate", 94, 116, 138),
    sw("3900", "Ocean Blue", 42, 140, 178),
    sw("4111", "Turquoise", 48, 168, 172),
    sw("4220", "Island Green", 62, 166, 128),
    sw("4610", "Deep Teal", 28, 102, 112),
    sw("5324", "Bright Green", 68, 164, 78),
    sw("5415", "Shamrock", 38, 136, 78),
    sw("5510", "Emerald", 30, 118, 72),
    sw("5633", "Pine Forest", 42, 98, 68),
    sw("5740", "Botanical Sage", 122, 150, 112),
    sw("5822", "Olive Moss", 104, 116, 62),
];

const DMC_COTTON: &[SwatchDef] = &[
    sw("B5200", "Snow White", 252, 252, 250),
    sw("Blanc", "White", 248, 246, 242),
    sw("Ecru", "Ecru Linen", 236, 226, 204),
    sw("310", "Black", 24, 24, 26),
    sw("321", "Christmas Red", 198, 42, 50),
    sw("666", "Bright Red", 216, 38, 46),
    sw("814", "Dark Garnet", 122, 28, 44),
    sw("815", "Medium Garnet", 148, 34, 48),
    sw("900", "Dark Burnt Orange", 206, 78, 38),
    sw("947", "Burnt Orange", 232, 96, 42),
    sw("740", "Tangerine", 242, 132, 44),
    sw("742", "Light Tangerine", 246, 176, 64),
    sw("725", "Topaz", 242, 198, 72),
    sw("3820", "Dark Straw Gold", 216, 162, 68),
    sw("444", "Dark Lemon", 246, 214, 46),
    sw("307", "Lemon", 250, 232, 92),
    sw("700", "Bright Green", 36, 134, 76),
    sw("702", "Kelly Green", 72, 158, 78),
    sw("699", "Christmas Green", 30, 108, 62),
    sw("890", "Ultra Dark Pistachio", 34, 82, 54),
    sw("3346", "Hunter Green", 76, 118, 68),
    sw("3347", "Medium Yellow Green", 118, 152, 86),
    sw("522", "Fern Sage", 126, 150, 116),
    sw("3052", "Medium Green Gray", 112, 128, 96),
    sw("3810", "Dark Turquoise", 48, 132, 142),
    sw("3844", "Dark Bright Turquoise", 42, 158, 176),
    sw("995", "Dark Electric Blue", 38, 108, 178),
    sw("796", "Dark Royal Blue", 32, 58, 126),
    sw("797", "Royal Blue", 42, 76, 152),
    sw("820", "Very Dark Royal Blue", 26, 44, 102),
    sw("939", "Very Dark Navy", 24, 34, 62),
    sw("931", "Medium Antique Blue", 96, 120, 142),
    sw("3755", "Baby Blue", 148, 186, 216),
    sw("550", "Very Dark Violet", 88, 42, 114),
    sw("552", "Medium Violet", 126, 76, 146),
    sw("209", "Dark Lavender", 154, 114, 176),
    sw("210", "Medium Lavender", 184, 156, 206),
    sw("602", "Medium Cranberry", 204, 62, 112),
    sw("818", "Baby Pink", 244, 204, 212),
    sw("3687", "Mauve", 184, 96, 116),
    sw("3830", "Terra Cotta", 182, 84, 64),
    sw("919", "Red Copper", 162, 66, 38),
    sw("434", "Light Brown", 156, 104, 64),
    sw("801", "Dark Coffee Brown", 98, 62, 42),
    sw("3371", "Black Brown", 54, 36, 28),
    sw("3865", "Winter White", 246, 242, 232),
    sw("415", "Pearl Gray", 196, 198, 202),
    sw("317", "Pewter Gray", 108, 112, 118),
];

const GUTERMANN: &[SwatchDef] = &[
    sw("1000", "Deep Black", 24, 25, 30),
    sw("1001", "Pure White", 252, 252, 249),
    sw("1002", "Natural Ivory", 243, 236, 220),
    sw("1011", "Slate Gray", 96, 114, 134),
    sw("1018", "Anthracite", 68, 72, 78),
    sw("1022", "Primrose Yellow", 246, 224, 92),
    sw("1023", "Canary Lemon", 244, 212, 48),
    sw("1025", "Sunflower Gold", 236, 176, 46),
    sw("1033", "Amethyst Violet", 96, 62, 134),
    sw("1039", "Cinnabar Red", 214, 72, 48),
    sw("1043", "Midnight Marine", 27, 42, 76),
    sw("1044", "Cobalt Blue", 40, 84, 168),
    sw("1046", "Nordic Teal", 36, 128, 132),
    sw("1051", "Alpine Emerald", 34, 136, 84),
    sw("1055", "Fawn Camel", 190, 146, 98),
    sw("1058", "Walnut Brown", 108, 66, 44),
    sw("1065", "Mandarin", 226, 112, 44),
    sw("1070", "Antique Brass", 210, 154, 66),
    sw("1071", "Chalk Cream", 238, 230, 210),
    sw("1076", "Plum Violet", 108, 48, 124),
    sw("1082", "Sand Linen", 220, 204, 176),
    sw("1095", "Horizon Sky", 112, 168, 206),
    sw("1112", "French Lavender", 136, 106, 172),
    sw("1115", "Tea Rose", 234, 168, 184),
    sw("1120", "Heather Mauve", 174, 116, 136),
    sw("1129", "Roasted Espresso", 58, 39, 31),
    sw("1137", "Ochre Honey", 218, 148, 44),
    sw("1147", "Signal Crimson", 180, 46, 40),
    sw("1169", "Merlot Wine", 122, 32, 48),
    sw("1177", "Olive Leaf", 114, 126, 62),
    sw("1181", "Sienna Rust", 178, 74, 40),
    sw("1192", "Cerise Magenta", 196, 48, 118),
    sw("1202", "Powder Blue", 162, 198, 224),
    sw("1218", "Sterling Silver", 190, 196, 202),
    sw("1220", "Granite Gray", 126, 130, 138),
    sw("1228", "Coral Reef", 236, 126, 94),
    sw("1250", "Eucalyptus Sage", 120, 150, 114),
    sw("1256", "Soft Lilac", 180, 156, 204),
    sw("1263", "Warm Copper", 174, 96, 52),
    sw("1289", "Steel Fjord", 78, 110, 148),
    sw("1293", "Aegean Aqua", 52, 162, 168),
    sw("1306", "Spring Lime", 160, 190, 70),
    sw("1370", "Black Forest Pine", 44, 108, 76),
    sw("1389", "Deep Spruce", 28, 74, 54),
    sw("1410", "Indigo Night", 42, 54, 106),
    sw("1425", "Terracotta Clay", 188, 92, 66),
    sw("1440", "Warm Parchment", 226, 214, 190),
    sw("1460", "Mulberry", 142, 46, 92),
];

fn brand_prefix(brand: ThreadBrand) -> &'static str {
    match brand {
        ThreadBrand::MadeiraRayon40 => "md",
        ThreadBrand::BrotherEmbroidery => "br",
        ThreadBrand::SulkyRayon => "sk",
        ThreadBrand::IsacordPoly => "is",
        ThreadBrand::DmcCotton => "dmc",
        ThreadBrand::Gutermann => "gt",
        ThreadBrand::Custom => "cu",
    }
}

fn brand_swatches(brand: ThreadBrand) -> &'static [SwatchDef] {
    match brand {
        ThreadBrand::MadeiraRayon40 | ThreadBrand::Custom => MADEIRA_RAYON_40,
        ThreadBrand::BrotherEmbroidery => BROTHER_EMBROIDERY,
        ThreadBrand::SulkyRayon => SULKY_RAYON,
        ThreadBrand::IsacordPoly => ISACORD_POLY,
        ThreadBrand::DmcCotton => DMC_COTTON,
        ThreadBrand::Gutermann => GUTERMANN,
    }
}

/// Return the full catalog of authentic thread colors for the requested brand.
pub fn thread_catalog(brand: ThreadBrand) -> Vec<ThreadColor> {
    let prefix = brand_prefix(brand);
    brand_swatches(brand)
        .iter()
        .map(|s| {
            let id = format!("t_{prefix}_{}", s.code.to_ascii_lowercase());
            ThreadColor::new(id, brand, s.code, s.name, s.r, s.g, s.b)
        })
        .collect()
}

/// Convert sRGB (`0..=255`) to CIE L*a*b* (D65 illuminant) for perceptual color matching.
pub fn rgb_to_lab(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    fn to_linear(v: u8) -> f64 {
        let c = f64::from(v) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    fn f_lab(t: f64) -> f64 {
        const DELTA: f64 = 6.0 / 29.0;
        if t > DELTA * DELTA * DELTA {
            t.cbrt()
        } else {
            t / (3.0 * DELTA * DELTA) + 4.0 / 29.0
        }
    }

    let rl = to_linear(r);
    let gl = to_linear(g);
    let bl = to_linear(b);

    // sRGB -> XYZ (D65)
    let x = (rl * 0.412_456_4 + gl * 0.357_576_1 + bl * 0.180_437_5) / 0.950_47;
    let y = rl * 0.212_672_9 + gl * 0.715_152_2 + bl * 0.072_175_0;
    let z = (rl * 0.019_333_9 + gl * 0.119_192_0 + bl * 0.950_304_1) / 1.088_83;

    let fx = f_lab(x);
    let fy = f_lab(y);
    let fz = f_lab(z);

    let l = 116.0 * fy - 16.0;
    let a = 500.0 * (fx - fy);
    let b_lab = 200.0 * (fy - fz);
    (l, a, b_lab)
}

/// Perceptual CIE94 textiles-weighted Lab color distance squared (smaller = closer match).
fn perceptual_lab_dist_sq(lab1: (f64, f64, f64), lab2: (f64, f64, f64)) -> f64 {
    let dl = lab1.0 - lab2.0;
    let da = lab1.1 - lab2.1;
    let db = lab1.2 - lab2.2;
    let c1 = (lab1.1 * lab1.1 + lab1.2 * lab1.2).sqrt();
    let c2 = (lab2.1 * lab2.1 + lab2.2 * lab2.2).sqrt();
    let dc = c1 - c2;
    let dh_sq = (da * da + db * db - dc * dc).max(0.0);

    // Textile-tuned CIE94 weights (kL = 1.25 balances luminance vs hue/chroma for dyed thread).
    let sl = 1.25;
    let sc = 1.0 + 0.045 * c1;
    let sh = 1.0 + 0.015 * c1;

    (dl / sl).powi(2) + (dc / sc).powi(2) + dh_sq / (sh * sh)
}

/// Match an arbitrary RGB color to the closest physical thread in `brand` using perceptual CIELAB.
pub fn nearest_thread(brand: ThreadBrand, r: u8, g: u8, b: u8) -> ThreadColor {
    let target_lab = rgb_to_lab(r, g, b);
    let catalog = thread_catalog(brand);
    catalog
        .into_iter()
        .min_by(|a, b_col| {
            let da = perceptual_lab_dist_sq(target_lab, rgb_to_lab(a.r, a.g, a.b));
            let db = perceptual_lab_dist_sq(target_lab, rgb_to_lab(b_col.r, b_col.g, b_col.b));
            da.total_cmp(&db)
        })
        .unwrap_or_else(|| ThreadColor::from_rgb("t_custom", "Matched Thread", r, g, b))
}
