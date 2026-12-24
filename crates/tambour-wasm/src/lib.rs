//! WebAssembly bindings exposing Tambour's Rust stitch compiler, machine codecs,
//! auto-digitizer, lettering/motif library, thread catalogs, multi-hoop splitter,
//! and offline Ed25519 licence verifier to the browser Studio.

use tambour_model::*;
use wasm_bindgen::prelude::*;

/// Pure-Rust implementation layer so all entrypoints can be thoroughly unit-tested
/// on native targets without invoking `JsValue` host imports.
mod api {
    use super::*;

    pub fn tambour_version() -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    pub fn list_showcase_json() -> String {
        serde_json::to_string(&tambour_lettering::list_showcase()).unwrap_or_else(|_| "[]".into())
    }

    pub fn get_showcase_doc_json(slug: &str) -> Result<String, String> {
        let doc = tambour_lettering::showcase_document(slug.trim())
            .ok_or_else(|| format!("Unknown showcase slug: '{slug}'"))?;
        serde_json::to_string(&doc).map_err(|e| format!("Failed to serialize showcase doc: {e}"))
    }

    pub fn list_fonts_json() -> String {
        serde_json::to_string(&tambour_lettering::list_fonts()).unwrap_or_else(|_| "[]".into())
    }

    pub fn list_motifs_json() -> String {
        serde_json::to_string(&tambour_lettering::list_motifs()).unwrap_or_else(|_| "[]".into())
    }

    pub fn list_hoops_json() -> String {
        serde_json::to_string(&HoopSpec::standard_hoops()).unwrap_or_else(|_| "[]".into())
    }

    pub fn list_fabric_presets_json() -> String {
        serde_json::to_string(&FabricType::all_presets()).unwrap_or_else(|_| "[]".into())
    }

    pub fn parse_thread_brand(brand_snake: &str) -> Result<ThreadBrand, String> {
        let norm = brand_snake.trim().to_ascii_lowercase().replace('-', "_");
        match norm.as_str() {
            "madeira_rayon40" | "madeira_rayon_40" | "madeira" => Ok(ThreadBrand::MadeiraRayon40),
            "brother_embroidery" | "brother" => Ok(ThreadBrand::BrotherEmbroidery),
            "sulky_rayon" | "sulky" => Ok(ThreadBrand::SulkyRayon),
            "isacord_poly" | "isacord" => Ok(ThreadBrand::IsacordPoly),
            "dmc_cotton" | "dmc" => Ok(ThreadBrand::DmcCotton),
            "gutermann" | "guetermann" => Ok(ThreadBrand::Gutermann),
            "custom" => Ok(ThreadBrand::Custom),
            _ => Err(format!(
                "Unknown thread brand '{brand_snake}'. Valid brands: madeira_rayon40, brother_embroidery, sulky_rayon, isacord_poly, dmc_cotton, gutermann, custom."
            )),
        }
    }

    pub fn parse_fabric_type(fabric_snake: &str) -> Result<FabricType, String> {
        let norm = fabric_snake.trim().to_ascii_lowercase().replace('-', "_");
        match norm.as_str() {
            "raw_linen" | "linen" => Ok(FabricType::RawLinen),
            "indigo_denim" | "denim" => Ok(FabricType::IndigoDenim),
            "cream_felt" | "wool_felt" | "felt" => Ok(FabricType::CreamFelt),
            "black_pique" | "pique" | "polo" => Ok(FabricType::BlackPique),
            "duck_canvas" | "canvas" => Ok(FabricType::DuckCanvas),
            "dark_velvet" | "velvet" => Ok(FabricType::DarkVelvet),
            "cotton_twill" | "twill" => Ok(FabricType::CottonTwill),
            "terry_towel" | "towel" | "terry" => Ok(FabricType::TerryTowel),
            _ => Err(format!(
                "Unknown fabric preset '{fabric_snake}'. Valid presets: raw_linen, indigo_denim, cream_felt, black_pique, duck_canvas, dark_velvet, cotton_twill, terry_towel."
            )),
        }
    }

    pub fn thread_catalog_json(brand_snake: &str) -> Result<String, String> {
        let brand = parse_thread_brand(brand_snake)?;
        let catalog = tambour_lettering::thread_catalog(brand);
        serde_json::to_string(&catalog)
            .map_err(|e| format!("Failed to serialize thread catalog: {e}"))
    }

    pub fn compile_document_json(doc_json: &str) -> Result<String, String> {
        let doc: TambourDocument = serde_json::from_str(doc_json)
            .map_err(|e| format!("Invalid TambourDocument JSON: {e}"))?;
        let plan = tambour_engine::compile_document(&doc).map_err(|e| e.to_string())?;
        serde_json::to_string(&plan).map_err(|e| format!("Failed to serialize CompiledPlan: {e}"))
    }

    pub fn optimize_sequence_json(doc_json: &str) -> Result<String, String> {
        let doc: TambourDocument = serde_json::from_str(doc_json)
            .map_err(|e| format!("Invalid TambourDocument JSON: {e}"))?;
        let optimized = tambour_engine::optimize_sequence(&doc);
        serde_json::to_string(&optimized)
            .map_err(|e| format!("Failed to serialize optimized document: {e}"))
    }

    pub fn apply_fabric_preset_json(doc_json: &str, fabric_snake: &str) -> Result<String, String> {
        let mut doc: TambourDocument = serde_json::from_str(doc_json)
            .map_err(|e| format!("Invalid TambourDocument JSON: {e}"))?;
        let fabric = parse_fabric_type(fabric_snake)?;
        tambour_engine::apply_fabric_preset(&mut doc, fabric);
        serde_json::to_string(&doc)
            .map_err(|e| format!("Failed to serialize updated document: {e}"))
    }

    pub fn split_multi_hoop_json(
        plan_json: &str,
        hoop_json: &str,
        overlap_mm: f64,
    ) -> Result<String, String> {
        let plan: CompiledPlan = serde_json::from_str(plan_json)
            .map_err(|e| format!("Invalid CompiledPlan JSON: {e}"))?;
        let hoop: HoopSpec =
            serde_json::from_str(hoop_json).map_err(|e| format!("Invalid HoopSpec JSON: {e}"))?;
        let tiles = tambour_engine::split_multi_hoop(&plan, &hoop, overlap_mm)
            .map_err(|e| e.to_string())?;
        serde_json::to_string(&tiles).map_err(|e| format!("Failed to serialize HoopTiles: {e}"))
    }

    fn normalize_extension(ext: &str) -> String {
        let trimmed = ext.trim();
        let after_dot = trimmed.rsplit('.').next().unwrap_or(trimmed);
        after_dot.to_ascii_lowercase()
    }

    pub fn import_machine_file_json(ext: &str, bytes: &[u8]) -> Result<String, String> {
        if bytes.is_empty() {
            return Err("Imported file is empty.".into());
        }
        let norm = normalize_extension(ext);
        let doc = match norm.as_str() {
            "tmb" | "json" => {
                let text = std::str::from_utf8(bytes)
                    .map_err(|e| format!("Invalid UTF-8 in .tmb project file: {e}"))?;
                TambourDocument::from_json(text)
                    .map_err(|e| format!("Invalid .tmb project JSON: {e}"))?
            }
            "svg" => {
                let svg_str = std::str::from_utf8(bytes)
                    .map_err(|e| format!("Invalid UTF-8 in .svg file: {e}"))?;
                tambour_formats::import_svg_paths(svg_str, 90.0).map_err(|e| e.to_string())?
            }
            other => {
                let format = MachineFormat::from_extension(other).ok_or_else(|| {
                    format!(
                        "Unsupported import format '.{other}'. Supported: .tmb, .svg, .dst, .pes, .jef, .exp, .vp3."
                    )
                })?;
                if !format.is_machine_binary() {
                    return Err(format!(
                        "Cannot import '.{}' as a stitch file. Supported: .tmb, .svg, .dst, .pes, .jef, .exp, .vp3.",
                        format.extension()
                    ));
                }
                let mut plan =
                    tambour_formats::decode_machine(format, bytes).map_err(|e| e.to_string())?;
                if plan.metrics.total_stitches == 0 && !plan.stitches.is_empty() {
                    tambour_engine::analyze_density(&mut plan);
                }
                tambour_formats::plan_to_document(&plan)
            }
        };
        serde_json::to_string(&doc)
            .map_err(|e| format!("Failed to serialize imported document: {e}"))
    }

    fn resolve_licence_status(licence_key: &str) -> LicenceStatus {
        if licence_key.trim().is_empty() {
            LicenceStatus::default()
        } else {
            tambour_licence::verify_builtin(licence_key, &[])
        }
    }

    fn enforce_gate(action: GatedAction, licence_key: &str) -> Result<(), String> {
        let status = resolve_licence_status(licence_key);
        if let Err(err) = tambour_licence::check_gate(action, &status) {
            if !licence_key.trim().is_empty() && !status.reason.is_empty() {
                return Err(format!(
                    "{err} (Supplied licence key rejected: {})",
                    status.reason
                ));
            }
            return Err(err.to_string());
        }
        Ok(())
    }

    pub fn export_format_bytes(
        doc_json: &str,
        format_ext: &str,
        licence_key: &str,
    ) -> Result<Vec<u8>, String> {
        let doc: TambourDocument = serde_json::from_str(doc_json)
            .map_err(|e| format!("Invalid TambourDocument JSON: {e}"))?;
        let norm = normalize_extension(format_ext);
        let format = MachineFormat::from_extension(&norm)
            .ok_or_else(|| format!("Unsupported export format: '{format_ext}'"))?;

        // `.tmb` saves the full parametric document cleanly without lossy stitch flattening.
        if format == MachineFormat::Tmb {
            let pretty = doc
                .to_json_pretty()
                .map_err(|e| format!("Failed to serialize .tmb project: {e}"))?;
            return Ok(pretty.into_bytes());
        }

        let plan = tambour_engine::compile_document(&doc).map_err(|e| e.to_string())?;
        if format.is_machine_binary() {
            enforce_gate(
                GatedAction::MachineExport {
                    stitch_count: plan.metrics.total_stitches,
                    width_mm: plan.metrics.width_mm.ceil().max(0.0) as u32,
                    height_mm: plan.metrics.height_mm.ceil().max(0.0) as u32,
                },
                licence_key,
            )?;
        } else if format == MachineFormat::Pdf {
            enforce_gate(GatedAction::PdfRunSheet, licence_key)?;
        }

        tambour_formats::encode_machine(format, &plan).map_err(|e| e.to_string())
    }

    pub fn export_plan_bytes(
        plan_json: &str,
        format_ext: &str,
        licence_key: &str,
    ) -> Result<Vec<u8>, String> {
        let plan: CompiledPlan = serde_json::from_str(plan_json)
            .map_err(|e| format!("Invalid CompiledPlan JSON: {e}"))?;
        let norm = normalize_extension(format_ext);
        let format = MachineFormat::from_extension(&norm)
            .ok_or_else(|| format!("Unsupported export format: '{format_ext}'"))?;

        if format.is_machine_binary() {
            enforce_gate(GatedAction::MultiHoopSplit, licence_key)?;
        } else if format == MachineFormat::Pdf {
            enforce_gate(GatedAction::PdfRunSheet, licence_key)?;
        }

        tambour_formats::encode_machine(format, &plan).map_err(|e| e.to_string())
    }

    fn parse_autodigitize_options(options_json: &str) -> Result<AutoDigitizeOptions, String> {
        let trimmed = options_json.trim();
        if trimmed.is_empty() || trimmed == "{}" {
            return Ok(AutoDigitizeOptions::default());
        }
        let mut base = serde_json::to_value(AutoDigitizeOptions::default())
            .map_err(|e| format!("Failed to construct default auto-digitize options: {e}"))?;
        let overrides: serde_json::Value = serde_json::from_str(trimmed)
            .map_err(|e| format!("Invalid AutoDigitizeOptions JSON: {e}"))?;
        if let (Some(base_map), Some(override_map)) = (base.as_object_mut(), overrides.as_object())
        {
            for (k, v) in override_map {
                base_map.insert(k.clone(), v.clone());
            }
            serde_json::from_value(base)
                .map_err(|e| format!("Invalid AutoDigitizeOptions field: {e}"))
        } else {
            Err("AutoDigitizeOptions JSON must be an object.".into())
        }
    }

    pub fn auto_digitize_image_json(bytes: &[u8], options_json: &str) -> Result<String, String> {
        let options = parse_autodigitize_options(options_json)?;
        let doc = tambour_autodigitize::auto_digitize_image_bytes(bytes, &options)
            .map_err(|e| e.to_string())?;
        serde_json::to_string(&doc)
            .map_err(|e| format!("Failed to serialize auto-digitized document: {e}"))
    }

    pub fn auto_digitize_svg_json(svg: &str, options_json: &str) -> Result<String, String> {
        let options = parse_autodigitize_options(options_json)?;
        let doc =
            tambour_autodigitize::auto_digitize_svg(svg, &options).map_err(|e| e.to_string())?;
        serde_json::to_string(&doc)
            .map_err(|e| format!("Failed to serialize auto-digitized SVG document: {e}"))
    }

    pub fn sample_sunset_png() -> Vec<u8> {
        tambour_autodigitize::generate_sample_sunset_png()
    }

    fn parse_revoked_ids(revoked_json: &str) -> Vec<String> {
        let trimmed = revoked_json.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            return Vec::new();
        };
        let arr = val
            .as_array()
            .or_else(|| val.get("revoked").and_then(serde_json::Value::as_array));
        let Some(items) = arr else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()))
            .map(ToOwned::to_owned)
            .collect()
    }

    pub fn verify_licence_json(key: &str, revoked_json: &str) -> String {
        let revoked = parse_revoked_ids(revoked_json);
        let status = tambour_licence::verify_builtin(key, &revoked);
        serde_json::to_string(&status).unwrap_or_else(|_| "{}".into())
    }
}

fn to_js_err(msg: String) -> JsValue {
    JsValue::from_str(&msg)
}

#[wasm_bindgen]
pub fn tambour_version() -> String {
    api::tambour_version()
}

#[wasm_bindgen]
pub fn list_showcase_json() -> String {
    api::list_showcase_json()
}

#[wasm_bindgen]
pub fn get_showcase_doc_json(slug: &str) -> Result<String, JsValue> {
    api::get_showcase_doc_json(slug).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn list_fonts_json() -> String {
    api::list_fonts_json()
}

#[wasm_bindgen]
pub fn list_motifs_json() -> String {
    api::list_motifs_json()
}

#[wasm_bindgen]
pub fn list_hoops_json() -> String {
    api::list_hoops_json()
}

#[wasm_bindgen]
pub fn list_fabric_presets_json() -> String {
    api::list_fabric_presets_json()
}

#[wasm_bindgen]
pub fn thread_catalog_json(brand_snake: &str) -> Result<String, JsValue> {
    api::thread_catalog_json(brand_snake).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn compile_document_json(doc_json: &str) -> Result<String, JsValue> {
    api::compile_document_json(doc_json).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn optimize_sequence_json(doc_json: &str) -> Result<String, JsValue> {
    api::optimize_sequence_json(doc_json).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn apply_fabric_preset_json(doc_json: &str, fabric_snake: &str) -> Result<String, JsValue> {
    api::apply_fabric_preset_json(doc_json, fabric_snake).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn split_multi_hoop_json(
    plan_json: &str,
    hoop_json: &str,
    overlap_mm: f64,
) -> Result<String, JsValue> {
    api::split_multi_hoop_json(plan_json, hoop_json, overlap_mm).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn import_machine_file_json(ext: &str, bytes: &[u8]) -> Result<String, JsValue> {
    api::import_machine_file_json(ext, bytes).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn export_format_bytes(
    doc_json: &str,
    format_ext: &str,
    licence_key: &str,
) -> Result<Vec<u8>, JsValue> {
    api::export_format_bytes(doc_json, format_ext, licence_key).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn export_plan_bytes(
    plan_json: &str,
    format_ext: &str,
    licence_key: &str,
) -> Result<Vec<u8>, JsValue> {
    api::export_plan_bytes(plan_json, format_ext, licence_key).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn auto_digitize_image_json(bytes: &[u8], options_json: &str) -> Result<String, JsValue> {
    api::auto_digitize_image_json(bytes, options_json).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn auto_digitize_svg_json(svg: &str, options_json: &str) -> Result<String, JsValue> {
    api::auto_digitize_svg_json(svg, options_json).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn sample_sunset_png() -> Vec<u8> {
    api::sample_sunset_png()
}

#[wasm_bindgen]
pub fn verify_licence_json(key: &str, revoked_json: &str) -> String {
    api::verify_licence_json(key, revoked_json)
}

#[cfg(test)]
mod tests {
    use super::api;
    use tambour_model::*;

    #[test]
    fn lists_metadata_catalogs_and_showcase() {
        assert!(!api::tambour_version().is_empty());

        let showcase: Vec<ShowcaseEntry> =
            serde_json::from_str(&api::list_showcase_json()).expect("valid showcase json");
        assert!(showcase.len() >= 10, "expected built-in showcase entries");

        let fonts: Vec<FontInfo> =
            serde_json::from_str(&api::list_fonts_json()).expect("valid fonts json");
        assert!(!fonts.is_empty());

        let motifs: Vec<MotifInfo> =
            serde_json::from_str(&api::list_motifs_json()).expect("valid motifs json");
        assert!(!motifs.is_empty());

        let hoops: Vec<HoopSpec> =
            serde_json::from_str(&api::list_hoops_json()).expect("valid hoops json");
        assert!(hoops.len() >= 6);

        let fabrics: Vec<FabricPreset> =
            serde_json::from_str(&api::list_fabric_presets_json()).expect("valid fabrics json");
        assert_eq!(fabrics.len(), 8);

        for brand in [
            "madeira_rayon40",
            "brother_embroidery",
            "sulky_rayon",
            "isacord_poly",
            "dmc_cotton",
            "gutermann",
            "custom",
        ] {
            let threads: Vec<ThreadColor> =
                serde_json::from_str(&api::thread_catalog_json(brand).expect("brand catalog"))
                    .expect("valid thread json");
            assert!(!threads.is_empty(), "empty catalog for {brand}");
        }
        assert!(api::thread_catalog_json("nonexistent_brand").is_err());
    }

    #[test]
    fn showcase_compile_optimize_and_fabric_preset_roundtrip() {
        let showcase: Vec<ShowcaseEntry> =
            serde_json::from_str(&api::list_showcase_json()).unwrap();
        let slug = &showcase[0].slug;
        let doc_json = api::get_showcase_doc_json(slug).expect("load showcase doc");
        assert!(api::get_showcase_doc_json("does-not-exist").is_err());

        let plan_json = api::compile_document_json(&doc_json).expect("compile showcase");
        let plan: CompiledPlan = serde_json::from_str(&plan_json).expect("valid compiled plan");
        assert!(plan.metrics.total_stitches > 0);
        assert!(!plan.color_stops.is_empty());

        let opt_json = api::optimize_sequence_json(&doc_json).expect("optimize sequence");
        let opt_doc: TambourDocument = serde_json::from_str(&opt_json).expect("valid opt doc");
        assert!(!opt_doc.objects.is_empty());

        let denim_json =
            api::apply_fabric_preset_json(&doc_json, "indigo_denim").expect("apply denim preset");
        let denim_doc: TambourDocument = serde_json::from_str(&denim_json).expect("valid denim");
        assert_eq!(denim_doc.fabric, FabricType::IndigoDenim);
        assert!(api::apply_fabric_preset_json(&doc_json, "unknown_cloth").is_err());
    }

    #[test]
    fn export_gating_and_machine_file_import_roundtrip() {
        // Small free-tier design (<5000 stitches, <=100x100mm)
        let mut small_doc = TambourDocument::new("free_test", "Free Tier Emblem");
        small_doc.objects.push(StitchObject {
            id: "s1".into(),
            name: "Circle Fill".into(),
            thread_id: small_doc.palette[0].id.clone(),
            visible: true,
            locked: false,
            group: None,
            geometry: ObjectGeometry::Fill {
                outer: BezierPath::circle(Point::new(0.0, 0.0), 12.0),
                holes: Vec::new(),
                pattern: FillPattern::TatamiStandard,
            },
            params: StitchParams::fill_default(30.0),
        });
        let small_json = serde_json::to_string(&small_doc).unwrap();

        // Free tier allows machine export within 5000 stitches and 100x100mm
        let dst = api::export_format_bytes(&small_json, "dst", "").expect("free dst export");
        assert!(dst.len() > 512);
        let pes = api::export_format_bytes(&small_json, ".pes", "").expect("free pes export");
        assert!(pes.starts_with(b"#PES"));
        let svg = api::export_format_bytes(&small_json, "svg", "").expect("free svg export");
        assert!(std::str::from_utf8(&svg).unwrap().contains("<svg"));
        let png = api::export_format_bytes(&small_json, "png", "").expect("free png export");
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        let tmb = api::export_format_bytes(&small_json, "tmb", "").expect("free tmb export");
        let tmb_reloaded: TambourDocument = serde_json::from_slice(&tmb).unwrap();
        assert_eq!(tmb_reloaded.objects.len(), 1);
        assert!(matches!(
            tmb_reloaded.objects[0].geometry,
            ObjectGeometry::Fill { .. }
        ));

        // PDF run sheet is always gated when unlicensed
        assert!(api::export_format_bytes(&small_json, "pdf", "").is_err());

        // Re-import DST, PES, SVG, and TMB cleanly
        let from_dst: TambourDocument =
            serde_json::from_str(&api::import_machine_file_json("dst", &dst).expect("import dst"))
                .unwrap();
        assert!(!from_dst.objects.is_empty());

        let from_pes: TambourDocument = serde_json::from_str(
            &api::import_machine_file_json("badge.pes", &pes).expect("import pes"),
        )
        .unwrap();
        assert!(!from_pes.objects.is_empty());

        let from_tmb: TambourDocument =
            serde_json::from_str(&api::import_machine_file_json("tmb", &tmb).expect("import tmb"))
                .unwrap();
        assert_eq!(from_tmb.title, "Free Tier Emblem");

        let simple_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect x="10" y="10" width="80" height="80" fill="#B03227"/></svg>"##;
        let from_svg: TambourDocument = serde_json::from_str(
            &api::import_machine_file_json("svg", simple_svg.as_bytes()).expect("import svg"),
        )
        .unwrap();
        assert!(!from_svg.objects.is_empty());

        assert!(api::import_machine_file_json("dst", &[]).is_err());
        assert!(api::import_machine_file_json("exe", b"nope").is_err());
    }

    #[test]
    fn oversized_design_gates_free_export_and_splits_multi_hoop() {
        // Large 160x80 mm design exceeds 100x100 mm free tier and splits cleanly into 100x100 hoops
        let mut big_doc = TambourDocument::new("big_banner", "Wide Banner");
        big_doc.hoop = HoopSpec::hoop_200x200();
        big_doc.objects.push(StitchObject {
            id: "wide_bar".into(),
            name: "Wide Satin".into(),
            thread_id: big_doc.palette[1].id.clone(),
            visible: true,
            locked: false,
            group: None,
            geometry: ObjectGeometry::Fill {
                outer: BezierPath::rect(Point::new(0.0, 0.0), 150.0, 40.0),
                holes: Vec::new(),
                pattern: FillPattern::TatamiStandard,
            },
            params: StitchParams::fill_default(0.0),
        });
        let big_json = serde_json::to_string(&big_doc).unwrap();

        // Unlicensed machine export must fail cleanly with licence message
        let err = api::export_format_bytes(&big_json, "pes", "").unwrap_err();
        assert!(
            err.contains("Free export") || err.contains("Licence"),
            "unexpected error: {err}"
        );

        let plan_json = api::compile_document_json(&big_json).expect("compile big doc");
        let hoop_json = serde_json::to_string(&HoopSpec::hoop_100x100()).unwrap();
        let tiles_json =
            api::split_multi_hoop_json(&plan_json, &hoop_json, 15.0).expect("split multi-hoop");
        let tiles: Vec<HoopTile> = serde_json::from_str(&tiles_json).expect("valid tiles");
        assert!(tiles.len() >= 2, "expected at least 2 tiles");
        assert!(!tiles[0].registration_marks.is_empty());

        let tile_plan_json = serde_json::to_string(&tiles[0].plan).unwrap();
        // Unlicensed multi-hoop machine export is gated; SVG preview works free
        assert!(api::export_plan_bytes(&tile_plan_json, "pes", "").is_err());
        let tile_svg =
            api::export_plan_bytes(&tile_plan_json, "svg", "").expect("free tile svg preview");
        assert!(std::str::from_utf8(&tile_svg).unwrap().contains("<svg"));
    }

    #[test]
    fn auto_digitize_image_and_svg_and_verify_licence() {
        let sunset = api::sample_sunset_png();
        assert!(sunset.starts_with(&[0x89, b'P', b'N', b'G']));

        let opts_json = serde_json::to_string(&AutoDigitizeOptions {
            max_colors: 4,
            target_width_mm: 75.0,
            ..AutoDigitizeOptions::default()
        })
        .unwrap();
        let doc_json =
            api::auto_digitize_image_json(&sunset, &opts_json).expect("auto-digitize sunset png");
        let doc: TambourDocument = serde_json::from_str(&doc_json).unwrap();
        assert!(!doc.objects.is_empty());

        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="36" fill="#D49B42"/></svg>"##;
        let svg_doc_json = api::auto_digitize_svg_json(svg, "{}").expect("auto-digitize svg");
        let svg_doc: TambourDocument = serde_json::from_str(&svg_doc_json).unwrap();
        assert!(!svg_doc.objects.is_empty());

        let bad_status: LicenceStatus =
            serde_json::from_str(&api::verify_licence_json("not-a-key", "[]")).unwrap();
        assert!(!bad_status.licensed);
        assert!(!bad_status.reason.is_empty());

        let revoked_status: LicenceStatus = serde_json::from_str(&api::verify_licence_json(
            "TMB1.bad.sig",
            r#"{"revoked":["lic_123"]}"#,
        ))
        .unwrap();
        assert!(!revoked_status.licensed);
    }
}
