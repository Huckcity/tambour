//! WebAssembly entrypoints for Tambour Studio (deepened by Stream F).

use tambour_model::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn tambour_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[wasm_bindgen]
pub fn list_showcase_json() -> String {
    serde_json::to_string(&tambour_lettering::list_showcase()).unwrap_or_else(|_| "[]".into())
}

#[wasm_bindgen]
pub fn get_showcase_doc_json(slug: &str) -> Result<String, JsValue> {
    let doc = tambour_lettering::showcase_document(slug)
        .ok_or_else(|| JsValue::from_str(&format!("Unknown showcase slug: {slug}")))?;
    serde_json::to_string(&doc).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn compile_document_json(doc_json: &str) -> Result<String, JsValue> {
    let doc: TambourDocument =
        serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let plan =
        tambour_engine::compile_document(&doc).map_err(|e| JsValue::from_str(&e.to_string()))?;
    serde_json::to_string(&plan).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn export_format_bytes(
    doc_json: &str,
    format_ext: &str,
    licence_key: &str,
) -> Result<Vec<u8>, JsValue> {
    let doc: TambourDocument =
        serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let format = MachineFormat::from_extension(format_ext)
        .ok_or_else(|| JsValue::from_str(&format!("Unsupported format: {format_ext}")))?;
    let plan =
        tambour_engine::compile_document(&doc).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let status = if licence_key.trim().is_empty() {
        LicenceStatus::default()
    } else {
        tambour_licence::verify_builtin(licence_key, &[])
    };
    if format.is_machine_binary() {
        tambour_licence::check_gate(
            GatedAction::MachineExport {
                stitch_count: plan.metrics.total_stitches,
                width_mm: plan.metrics.width_mm.ceil() as u32,
                height_mm: plan.metrics.height_mm.ceil() as u32,
            },
            &status,
        )
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    } else if format == MachineFormat::Pdf {
        tambour_licence::check_gate(GatedAction::PdfRunSheet, &status)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
    }
    tambour_formats::encode_machine(format, &plan).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn verify_licence_json(key: &str) -> String {
    let status = tambour_licence::verify_builtin(key, &[]);
    serde_json::to_string(&status).unwrap_or_else(|_| "{}".into())
}
