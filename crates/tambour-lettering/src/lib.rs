//! Walking skeleton for `tambour-lettering` (deepened by Stream D).

use tambour_model::*;

pub fn list_fonts() -> Vec<FontInfo> {
    vec![FontInfo {
        id: "atelier_block".into(),
        name: "Atelier Block".into(),
        category: "Satin Sans".into(),
        min_height_mm: 8.0,
        max_height_mm: 60.0,
        recommended_stitch: "Satin".into(),
        description: "Bold digitized satin block lettering.".into(),
    }]
}

pub fn list_motifs() -> Vec<MotifInfo> {
    vec![MotifInfo {
        id: "star_8".into(),
        name: "Eight-Point Star".into(),
        category: "Geometric".into(),
        default_size_mm: 16.0,
    }]
}

pub fn thread_catalog(brand: ThreadBrand) -> Vec<ThreadColor> {
    ThreadColor::default_palette()
        .into_iter()
        .map(|mut t| {
            t.brand = brand;
            t
        })
        .collect()
}

pub fn nearest_thread(brand: ThreadBrand, r: u8, g: u8, b: u8) -> ThreadColor {
    let cat = thread_catalog(brand);
    cat.into_iter()
        .min_by_key(|t| {
            let dr = i32::from(t.r) - i32::from(r);
            let dg = i32::from(t.g) - i32::from(g);
            let db = i32::from(t.b) - i32::from(b);
            dr * dr + dg * dg + db * db
        })
        .unwrap_or_else(|| ThreadColor::from_rgb("t_custom", "Matched Thread", r, g, b))
}

pub fn expand_text(obj: &StitchObject) -> Vec<StitchObject> {
    let ObjectGeometry::Text {
        text,
        height_mm,
        letter_spacing_mm,
        origin,
        ..
    } = &obj.geometry
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let step = height_mm * 0.65 + letter_spacing_mm;
    let total_w = (text.chars().count().saturating_sub(1) as f64) * step;
    let start_x = origin.x - total_w * 0.5;
    for (idx, ch) in text.chars().enumerate() {
        if ch.is_whitespace() {
            continue;
        }
        let cx = start_x + idx as f64 * step;
        let rail = SatinRail::from_centerline(
            &[
                Point::new(cx, origin.y - height_mm * 0.45),
                Point::new(cx, origin.y + height_mm * 0.45),
            ],
            (height_mm * 0.22).clamp(1.6, 5.5),
        );
        out.push(StitchObject {
            id: format!("{}_g{idx}", obj.id),
            name: format!("{} ({ch})", obj.name),
            thread_id: obj.thread_id.clone(),
            visible: obj.visible,
            locked: obj.locked,
            group: Some(obj.id.clone()),
            geometry: ObjectGeometry::Satin { rail },
            params: obj.params.clone(),
        });
    }
    out
}

pub fn expand_motif(obj: &StitchObject) -> Vec<StitchObject> {
    let ObjectGeometry::Motif { origin, scale, .. } = &obj.geometry else {
        return Vec::new();
    };
    let r = 8.0 * scale.abs().max(0.2);
    let path = BezierPath::circle(*origin, r);
    vec![StitchObject {
        id: format!("{}_m0", obj.id),
        name: obj.name.clone(),
        thread_id: obj.thread_id.clone(),
        visible: obj.visible,
        locked: obj.locked,
        group: Some(obj.id.clone()),
        geometry: ObjectGeometry::Run {
            path,
            style: RunStyle::TripleBean,
            width_mm: 2.0,
        },
        params: obj.params.clone(),
    }]
}

pub fn expand_motif_run(
    path: &BezierPath,
    _motif_id: &str,
    _spacing_mm: f64,
    _width_mm: f64,
) -> Vec<Vec<Point>> {
    path.flatten(0.2)
}

pub fn list_showcase() -> Vec<ShowcaseEntry> {
    vec![ShowcaseEntry {
        slug: "espresso-cup".into(),
        title: "Espresso Cup Patch".into(),
        category: "Starter Patch".into(),
        milestone: "M1".into(),
        summary: "A warm cafe espresso cup patch with steam curls for a denim apron pocket.".into(),
        free_tier: true,
    }]
}

pub fn showcase_document(slug: &str) -> Option<TambourDocument> {
    if slug != "espresso-cup" {
        return None;
    }
    let mut doc = TambourDocument::new("espresso-cup", "Espresso Cup Patch");
    doc.fabric = FabricType::IndigoDenim;
    doc.hoop = HoopSpec::hoop_100x100();
    doc.objects.push(StitchObject {
        id: "cup_body".into(),
        name: "Ceramic Cup".into(),
        thread_id: "t_ivory".into(),
        visible: true,
        locked: false,
        group: None,
        geometry: ObjectGeometry::Fill {
            outer: BezierPath::rect(Point::new(0.0, -5.0), 36.0, 26.0),
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        params: StitchParams::fill_default(15.0),
    });
    doc.objects.push(StitchObject {
        id: "saucer".into(),
        name: "Brass Saucer".into(),
        thread_id: "t_gold".into(),
        visible: true,
        locked: false,
        group: None,
        geometry: ObjectGeometry::Satin {
            rail: SatinRail::from_centerline(
                &[Point::new(-24.0, -21.0), Point::new(24.0, -21.0)],
                4.2,
            ),
        },
        params: StitchParams::satin_default(),
    });
    Some(doc)
}
