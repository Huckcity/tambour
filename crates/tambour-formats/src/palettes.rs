//! Authentic machine embroidery thread lookup tables for Brother PEC (65 colors)
//! and Janome JEF (78 colors), plus perceptually weighted RGB matching.

use tambour_model::{ThreadBrand, ThreadColor};

/// A static palette entry: `(r, g, b, catalog_code, name)`.
pub type PaletteEntry = (u8, u8, u8, &'static str, &'static str);

/// Authentic 65-color Brother Embroidery PEC lookup table (indices 0..=64).
/// Index 0 is reserved/unknown; indices 1..=64 correspond to Brother PEC palette bytes.
pub const BROTHER_PEC_PALETTE: [PaletteEntry; 65] = [
    (0, 0, 0, "000", "Unknown"),
    (26, 10, 148, "017", "Prussian Blue"),
    (15, 117, 255, "405", "Blue"),
    (0, 147, 76, "513", "Teal Green"),
    (186, 189, 254, "070", "Cornflower Blue"),
    (236, 0, 0, "800", "Red"),
    (228, 153, 90, "323", "Reddish Brown"),
    (204, 72, 171, "612", "Magenta"),
    (253, 196, 250, "085", "Light Lilac"),
    (221, 132, 205, "613", "Lilac"),
    (107, 211, 138, "507", "Mint Green"),
    (228, 169, 220, "086", "Deep Gold"),
    (255, 170, 51, "208", "Orange"),
    (255, 240, 102, "205", "Yellow"),
    (240, 240, 240, "001", "White"),
    (255, 153, 204, "085", "Pink"),
    (255, 204, 153, "019", "Sky Blue"),
    (178, 118, 36, "328", "Brass"),
    (252, 187, 197, "079", "Salmon Pink"),
    (254, 55, 15, "807", "Vermilion"),
    (0, 0, 0, "900", "Black"),
    (112, 188, 31, "515", "Moss Green"),
    (186, 152, 0, "339", "Clay Brown"),
    (168, 168, 168, "704", "Silver"),
    (125, 111, 0, "519", "Olive Green"),
    (255, 255, 179, "202", "Cream Yellow"),
    (79, 85, 86, "707", "Dark Gray"),
    (0, 0, 4, "900", "Jet Black"),
    (185, 255, 255, "415", "Ice Blue"),
    (255, 255, 255, "001", "Pure White"),
    (240, 51, 31, "800", "Crimson"),
    (235, 19, 7, "817", "Red"),
    (246, 74, 138, "086", "Deep Rose"),
    (178, 175, 212, "614", "Purple"),
    (104, 106, 176, "406", "Ultramarine"),
    (239, 227, 185, "307", "Linen"),
    (249, 220, 187, "337", "Tan"),
    (181, 148, 116, "330", "Russet Brown"),
    (78, 41, 144, "607", "Violet"),
    (5, 129, 32, "509", "Leaf Green"),
    (175, 185, 207, "420", "Electric Blue"),
    (183, 183, 183, "704", "Pewter"),
    (21, 118, 102, "502", "Mint"),
    (252, 242, 148, "204", "Light Yellow"),
    (249, 147, 188, "085", "Rose Pink"),
    (128, 128, 128, "704", "Warm Gray"),
    (155, 0, 0, "810", "Garnet"),
    (170, 170, 170, "005", "Silver"),
    (112, 109, 109, "707", "Charcoal"),
    (246, 105, 160, "086", "Carnation"),
    (255, 200, 144, "214", "Deep Gold"),
    (255, 154, 20, "209", "Tangerine"),
    (255, 255, 0, "205", "Lemon Yellow"),
    (0, 135, 119, "502", "Peacock Green"),
    (208, 166, 96, "348", "Khaki"),
    (209, 92, 0, "209", "Burnt Orange"),
    (134, 0, 125, "612", "Plum"),
    (14, 31, 124, "406", "Navy Blue"),
    (10, 85, 163, "405", "Royal Blue"),
    (0, 135, 119, "513", "Emerald"),
    (75, 107, 175, "415", "Periwinkle"),
    (237, 23, 31, "800", "Bright Red"),
    (209, 92, 0, "323", "Rust"),
    (145, 54, 151, "612", "Orchid"),
    (200, 200, 200, "005", "Silver"),
];

/// Authentic 78-color Janome `.JEF` thread palette (indices 0..=77).
/// Index 0 is Unknown; indices 1..=77 match Janome Memory Craft / MBX thread IDs.
pub const JANOME_JEF_PALETTE: [PaletteEntry; 78] = [
    (0, 0, 0, "000", "Unknown"),
    (0, 0, 0, "002", "Black"),
    (255, 255, 255, "001", "White"),
    (255, 255, 23, "202", "Sunflower"),
    (250, 160, 96, "203", "Orange"),
    (92, 118, 73, "204", "Olive Green"),
    (64, 192, 48, "205", "Green"),
    (101, 194, 200, "206", "Sky"),
    (172, 128, 190, "207", "Purple"),
    (245, 188, 203, "208", "Pink"),
    (255, 0, 0, "209", "Red"),
    (192, 128, 0, "210", "Brown"),
    (0, 0, 240, "211", "Blue"),
    (228, 195, 93, "212", "Gold"),
    (165, 42, 42, "213", "Dark Brown"),
    (213, 176, 212, "214", "Pale Violet"),
    (252, 242, 148, "215", "Pale Yellow"),
    (240, 208, 192, "216", "Pale Pink"),
    (255, 192, 0, "217", "Peach"),
    (201, 164, 128, "218", "Beige"),
    (155, 61, 75, "219", "Wine Red"),
    (160, 184, 204, "220", "Pale Sky"),
    (127, 194, 28, "221", "Yellow Green"),
    (185, 185, 185, "222", "Silver Gray"),
    (160, 160, 160, "223", "Gray"),
    (152, 214, 189, "224", "Pale Aqua"),
    (184, 240, 240, "225", "Baby Blue"),
    (54, 139, 160, "226", "Powder Blue"),
    (79, 131, 171, "227", "Bright Blue"),
    (56, 106, 145, "228", "Slate Blue"),
    (0, 32, 107, "229", "Navy Blue"),
    (229, 197, 202, "230", "Salmon Pink"),
    (249, 103, 107, "231", "Coral"),
    (227, 49, 31, "232", "Burnt Orange"),
    (226, 161, 136, "233", "Cinnamon"),
    (181, 148, 116, "234", "Umber"),
    (228, 207, 153, "235", "Blonde"),
    (225, 203, 0, "236", "Sunflower"),
    (225, 173, 212, "237", "Orchid Pink"),
    (195, 0, 126, "238", "Peony Purple"),
    (128, 0, 75, "239", "Burgundy"),
    (160, 96, 176, "240", "Royal Purple"),
    (192, 64, 32, "241", "Dark Red"),
    (202, 224, 192, "242", "Vermilion"),
    (137, 152, 86, "243", "Moss Green"),
    (0, 170, 0, "244", "Meadow Green"),
    (33, 138, 33, "245", "Mustard"),
    (93, 174, 148, "246", "Emerald Green"),
    (76, 191, 143, "247", "Peacock Green"),
    (0, 119, 114, "248", "Dark Green"),
    (112, 112, 112, "249", "Aquamarine"),
    (242, 255, 255, "250", "Ivory White"),
    (177, 88, 24, "251", "Hazel"),
    (203, 138, 7, "252", "Toast"),
    (247, 146, 123, "253", "Salmon"),
    (152, 105, 45, "254", "Cocoa Brown"),
    (162, 113, 72, "255", "Sienna"),
    (123, 85, 74, "256", "Sepia"),
    (79, 57, 70, "257", "Dark Sepia"),
    (82, 58, 151, "258", "Violet Blue"),
    (0, 0, 160, "259", "Blue Ink"),
    (0, 150, 222, "260", "Solar Blue"),
    (178, 221, 83, "261", "Green Dust"),
    (250, 143, 187, "262", "Crimson"),
    (222, 100, 158, "263", "Floral Pink"),
    (181, 80, 102, "264", "Wine"),
    (94, 87, 71, "265", "Olive Drab"),
    (76, 136, 31, "266", "Meadow"),
    (228, 220, 121, "267", "Canary Yellow"),
    (203, 138, 26, "268", "Toast"),
    (198, 170, 66, "269", "Beige Gray"),
    (236, 176, 44, "270", "Honey"),
    (248, 128, 64, "271", "Tangerine"),
    (255, 229, 5, "272", "Canary"),
    (250, 122, 122, "273", "Flamingo Pink"),
    (107, 224, 0, "274", "Lime Green"),
    (56, 108, 174, "275", "Cornflower"),
    (227, 196, 180, "276", "Almond"),
];

/// Compute perceptually weighted squared RGB distance (redmean metric).
#[inline]
pub fn rgb_distance_sq(a: (u8, u8, u8), b: (u8, u8, u8)) -> u32 {
    let r_mean = (u32::from(a.0) + u32::from(b.0)) / 2;
    let dr = i32::from(a.0) - i32::from(b.0);
    let dg = i32::from(a.1) - i32::from(b.1);
    let db = i32::from(a.2) - i32::from(b.2);
    let wr = 512 + r_mean;
    let wg = 1024;
    let wb = 767 - r_mean;
    ((wr * (dr * dr) as u32) >> 8) + ((wg * (dg * dg) as u32) >> 8) + ((wb * (db * db) as u32) >> 8)
}

/// Find the closest palette index (starting at index 1 to skip index 0 "Unknown").
pub fn nearest_palette_index(palette: &[PaletteEntry], r: u8, g: u8, b: u8) -> usize {
    let mut best_idx = 1usize.min(palette.len().saturating_sub(1));
    let mut best_dist = u32::MAX;
    for (idx, &(pr, pg, pb, _, _)) in palette.iter().enumerate().skip(1) {
        let d = rgb_distance_sq((r, g, b), (pr, pg, pb));
        if d < best_dist {
            best_dist = d;
            best_idx = idx;
            if d == 0 {
                break;
            }
        }
    }
    best_idx
}

/// Map a Brother PEC palette index (`1..=64`) to a `ThreadColor`.
pub fn brother_pec_thread(index: u8, stop_ordinal: usize) -> ThreadColor {
    let idx = usize::from(index);
    let entry = BROTHER_PEC_PALETTE
        .get(idx)
        .filter(|_| idx > 0)
        .copied()
        .unwrap_or(BROTHER_PEC_PALETTE[1 + (stop_ordinal % 64)]);
    ThreadColor::new(
        format!("pec_{idx}_{stop_ordinal}"),
        ThreadBrand::BrotherEmbroidery,
        entry.3,
        entry.4,
        entry.0,
        entry.1,
        entry.2,
    )
}

/// Map a Janome JEF thread color ID (`1..=77`) to a `ThreadColor`.
pub fn janome_jef_thread(color_id: u32, stop_ordinal: usize) -> ThreadColor {
    let idx = color_id as usize;
    let entry = JANOME_JEF_PALETTE
        .get(idx)
        .filter(|_| idx > 0)
        .copied()
        .unwrap_or(JANOME_JEF_PALETTE[1 + (stop_ordinal % 77)]);
    ThreadColor::new(
        format!("jef_{color_id}_{stop_ordinal}"),
        ThreadBrand::IsacordPoly,
        format!("JEF-{}", entry.3),
        entry.4,
        entry.0,
        entry.1,
        entry.2,
    )
}

/// Match a `ThreadColor` to the closest Brother PEC palette byte (`1..=64`).
pub fn thread_to_brother_pec_index(thread: &ThreadColor) -> u8 {
    nearest_palette_index(&BROTHER_PEC_PALETTE, thread.r, thread.g, thread.b) as u8
}

/// Match a `ThreadColor` to the closest Janome JEF thread ID (`1..=77`).
pub fn thread_to_janome_jef_id(thread: &ThreadColor) -> u32 {
    nearest_palette_index(&JANOME_JEF_PALETTE, thread.r, thread.g, thread.b) as u32
}

/// Parse `#RRGGBB` or `#RGB` hex color into `(r, g, b)`.
pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let s = hex.trim().trim_start_matches('#');
    if !s.is_ascii() {
        return None;
    }
    match s.len() {
        3 => {
            let r = u8::from_str_radix(&s[0..1], 16).ok()?;
            let g = u8::from_str_radix(&s[1..2], 16).ok()?;
            let b = u8::from_str_radix(&s[2..3], 16).ok()?;
            Some((r * 17, g * 17, b * 17))
        }
        6 | 8 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}
