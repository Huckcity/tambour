//! True digitized stitch-column fonts, decorative motifs, authentic thread brand
//! catalogs, and all 18 handcrafted Tambour Showcase `.tmb` projects.

mod fonts;
mod geom_util;
mod motifs;
mod showcase;
mod threads;

use tambour_model::*;

/// List metadata for all built-in true digitized stitch-column fonts.
pub fn list_fonts() -> Vec<FontInfo> {
    fonts::list_fonts()
}

/// List metadata for all built-in parametric decorative motifs and frames.
pub fn list_motifs() -> Vec<MotifInfo> {
    motifs::list_motifs()
}

/// Return the full authentic color catalog for an embroidery thread brand.
pub fn thread_catalog(brand: ThreadBrand) -> Vec<ThreadColor> {
    threads::thread_catalog(brand)
}

/// Match an arbitrary RGB value to the closest physical thread in `brand` via perceptual CIELAB.
pub fn nearest_thread(brand: ThreadBrand, r: u8, g: u8, b: u8) -> ThreadColor {
    threads::nearest_thread(brand, r, g, b)
}

/// Expand a `Text` `StitchObject` into ordered primitive `Satin` or `Run` `StitchObject`s.
pub fn expand_text(obj: &StitchObject) -> Vec<StitchObject> {
    fonts::expand_text(obj)
}

/// Expand a `Motif` `StitchObject` into ordered primitive `Satin`, `Run`, or `Fill` objects.
pub fn expand_motif(obj: &StitchObject) -> Vec<StitchObject> {
    motifs::expand_motif(obj)
}

/// Step a decorative motif cleanly along any straight or curved `BezierPath` with tangent rotation.
pub fn expand_motif_run(
    path: &BezierPath,
    motif_id: &str,
    spacing_mm: f64,
    width_mm: f64,
) -> Vec<Vec<Point>> {
    motifs::expand_motif_run(path, motif_id, spacing_mm, width_mm)
}

/// List metadata for all 18 built-in Tambour Showcase projects.
pub fn list_showcase() -> Vec<ShowcaseEntry> {
    showcase::list_showcase()
}

/// Load the complete parametric `.tmb` `TambourDocument` for a showcase slug.
pub fn showcase_document(slug: &str) -> Option<TambourDocument> {
    showcase::showcase_document(slug)
}
