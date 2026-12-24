//! All 18 handcrafted museum-grade Tambour Showcase `.tmb` projects.

mod m1;
mod m2;

use tambour_model::*;

/// Return catalog metadata for all 18 built-in showcase projects (matching `docs/SHOWCASE.md`).
pub fn list_showcase() -> Vec<ShowcaseEntry> {
    vec![
        se(
            "espresso-cup",
            "Espresso Cup Patch",
            "Starter Patch",
            "M1",
            "A warm café espresso cup patch with brass saucer, crema highlight, and steam curls on indigo denim.",
            true,
        ),
        se(
            "varsity-monogram",
            "Varsity Monogram",
            "Monogram",
            "M1",
            "A bold 3-letter collegiate varsity monogram (A·G·B) in brass gold satin framed by a crimson-trimmed shield.",
            false,
        ),
        se(
            "lavender-sprig",
            "Provençal Lavender Sprig",
            "Botanical",
            "M1",
            "Three arched stem-stitch stalks crowned with 26 angled satin lavender florets tied in a crimson bow.",
            false,
        ),
        se(
            "atelier-crest",
            "Atelier Belfast Crest",
            "Badge & Crest",
            "M1",
            "Circular heritage badge with arched Belfast Serif typography, paired laurel branches, and compass emblem.",
            false,
        ),
        se(
            "mountain-badge",
            "Alpine Mountain Badge",
            "Landscape Patch",
            "M1",
            "Layered Alpine trail patch with hole-cut sky fill, golden sun, wave-stitched snow peaks, and satin pines.",
            false,
        ),
        se(
            "honeybee-patch",
            "Honeybee & Honeycomb Patch",
            "Nature Patch",
            "M1",
            "Seven interlocking golden honeycomb cells topped with a detailed satin honeybee and delicate veined wings.",
            false,
        ),
        se(
            "koi-medallion",
            "Koi Pond Medallion",
            "Fine Art",
            "M1",
            "An S-curved calico koi swimming through ripple-stitched indigo pond water inside a 150 mm round hoop.",
            false,
        ),
        se(
            "art-deco-monogram",
            "Art Deco Heirloom Monogram",
            "Monogram",
            "M1",
            "Luminous gold Crest Monogram (E·M·H) framed in stepped Art Deco satin diamonds and corner fan filigree.",
            false,
        ),
        se(
            "wildflower-wreath",
            "Meadow Wildflower Wreath",
            "Botanical",
            "M1",
            "Circular sage vine wreath with crimson poppies, chamomile daisies, lavender sprigs, and Tambour Script center.",
            false,
        ),
        se(
            "sashiko-asanoha",
            "Sashiko Asanoha Block",
            "Sashiko & Quilt",
            "M1",
            "Traditional Japanese Asanoha hemp-leaf lattice stitched purely in architectural warm-ivory triple-bean.",
            false,
        ),
        se(
            "autumn-maple",
            "Autumn Maple Leaf",
            "Botanical",
            "M1",
            "Five-lobed sculpted maple leaf with alternating tatami grain angles across crimson, vermilion, and ochre.",
            false,
        ),
        se(
            "nautical-anchor",
            "North Sea Maritime Anchor",
            "Maritime",
            "M1",
            "Classic ivory maritime anchor wrapped in twisted gold-and-crimson rope satin with 5.5 mm Micro Run caption.",
            false,
        ),
        se(
            "celtic-knot-border",
            "Emerald Celtic Braid Border",
            "Trim & Border",
            "M2",
            "Interwoven emerald and brass gold continuous 3-strand Celtic satin plait framed by running gold rails.",
            false,
        ),
        se(
            "fox-woodcut",
            "Woodland Red Fox",
            "Illustration",
            "M2",
            "Curled woodland red fox built from multi-directional fur tatami fills on dark velvet with night-sky stars.",
            false,
        ),
        se(
            "vintage-bicycle",
            "French Town Bicycle",
            "Fine Line Craft",
            "M2",
            "Fine-line French town bicycle with spoked wheels, slim brass satin frame, and flower-filled wicker basket.",
            false,
        ),
        se(
            "botanical-bookmark",
            "Heirloom Botanical Bookmark",
            "Lace & Heirloom",
            "M2",
            "Slender 46×148 mm scalloped brass filigree bookmark with cross-stitch lattice panels and centered daisy.",
            false,
        ),
        se(
            "sunset-autodigitize",
            "Coastal Sunset Badge",
            "Auto-Digitize Showcase",
            "M2",
            "Layered coastal sunset medallion in Madeira thread colors with sun disc, wave ocean, and pine headland.",
            false,
        ),
        se(
            "jacket-back-banner",
            "Atelier Jacket-Back Crest",
            "Commercial / Multi-Hoop",
            "M2",
            "Oversized 260×170 mm winged jacket-back banner built to exercise automatic multi-hoop splitting.",
            false,
        ),
    ]
}

fn se(
    slug: &str,
    title: &str,
    category: &str,
    milestone: &str,
    summary: &str,
    free_tier: bool,
) -> ShowcaseEntry {
    ShowcaseEntry {
        slug: slug.into(),
        title: title.into(),
        category: category.into(),
        milestone: milestone.into(),
        summary: summary.into(),
        free_tier,
    }
}

/// Build the full parametric `TambourDocument` for any of the 18 showcase slugs.
pub fn showcase_document(slug: &str) -> Option<TambourDocument> {
    match slug.trim().to_ascii_lowercase().as_str() {
        "espresso-cup" => Some(m1::espresso_cup()),
        "varsity-monogram" => Some(m1::varsity_monogram()),
        "lavender-sprig" => Some(m1::lavender_sprig()),
        "atelier-crest" => Some(m1::atelier_crest()),
        "mountain-badge" => Some(m1::mountain_badge()),
        "honeybee-patch" => Some(m1::honeybee_patch()),
        "koi-medallion" => Some(m1::koi_medallion()),
        "art-deco-monogram" => Some(m1::art_deco_monogram()),
        "wildflower-wreath" => Some(m1::wildflower_wreath()),
        "sashiko-asanoha" => Some(m2::sashiko_asanoha()),
        "autumn-maple" => Some(m2::autumn_maple()),
        "nautical-anchor" => Some(m2::nautical_anchor()),
        "celtic-knot-border" => Some(m2::celtic_knot_border()),
        "fox-woodcut" => Some(m2::fox_woodcut()),
        "vintage-bicycle" => Some(m2::vintage_bicycle()),
        "botanical-bookmark" => Some(m2::botanical_bookmark()),
        "sunset-autodigitize" => Some(m2::sunset_autodigitize()),
        "jacket-back-banner" => Some(m2::jacket_back_banner()),
        _ => None,
    }
}

pub(crate) fn base_doc(
    slug: &str,
    title: &str,
    notes: &str,
    hoop: HoopSpec,
    fabric: FabricType,
) -> TambourDocument {
    let mut doc = TambourDocument::new(slug, title);
    doc.author = "Tambour Atelier · Belfast".into();
    doc.notes = notes.into();
    doc.hoop = hoop;
    doc.fabric = fabric;
    // Ensure handy additional authentic Madeira Rayon 40 accent shades are available.
    doc.ensure_thread(ThreadColor::new(
        "t_violet",
        ThreadBrand::MadeiraRayon40,
        "1033",
        "Deep Provençal Violet",
        91,
        62,
        130,
    ));
    doc.ensure_thread(ThreadColor::new(
        "t_sky",
        ThreadBrand::MadeiraRayon40,
        "1095",
        "Alpine Sky Blue",
        108,
        166,
        205,
    ));
    doc.ensure_thread(ThreadColor::new(
        "t_marigold",
        ThreadBrand::MadeiraRayon40,
        "1025",
        "Marigold Gold",
        240,
        178,
        42,
    ));
    doc.ensure_thread(ThreadColor::new(
        "t_russet",
        ThreadBrand::MadeiraRayon40,
        "1181",
        "Russet Fox",
        178,
        72,
        38,
    ));
    doc
}
