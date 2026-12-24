use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use tambour_model::*;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tambour-cli-test-{}-{}-{n}",
        label,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

fn cli_cmd(config_dir: &PathBuf) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tambour"));
    cmd.env("XDG_CONFIG_HOME", config_dir);
    cmd.env_remove("TAMBOUR_LICENCE_KEY");
    cmd
}

#[test]
fn showcase_list_and_export_all_generate_manifest_and_assets() {
    let dir = temp_dir("showcase");
    let cfg = dir.join("cfg");
    let export_dir = dir.join("gallery");

    let list = cli_cmd(&cfg)
        .args(["showcase", "--json"])
        .output()
        .expect("run showcase --json");
    assert!(
        list.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&list.stderr)
    );
    let entries: Vec<serde_json::Value> =
        serde_json::from_slice(&list.stdout).expect("valid showcase JSON");
    assert!(!entries.is_empty());
    assert!(entries.iter().any(|e| e["slug"] == "espresso-cup"));

    let export = cli_cmd(&cfg)
        .args([
            "showcase",
            "--export-all",
            export_dir.to_str().unwrap(),
            "--formats",
            "tmb,dst,pes,png,pdf",
            "--png-size",
            "128",
        ])
        .output()
        .expect("run showcase --export-all");
    assert!(
        export.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&export.stderr)
    );

    let manifest_bytes = std::fs::read(export_dir.join("manifest.json")).expect("manifest.json");
    let manifest: serde_json::Value =
        serde_json::from_slice(&manifest_bytes).expect("parse manifest.json");
    assert!(manifest["count"].as_u64().unwrap() >= 1);
    let item = &manifest["items"][0];
    assert_eq!(item["slug"], "espresso-cup");
    assert!(item["stitches"].as_u64().unwrap() > 0);
    assert!(item["files"]["tmb"].is_string());
    assert!(item["files"]["png"].is_string());
    assert!(export_dir.join("espresso-cup.tmb").exists());
    assert!(export_dir.join("espresso-cup.dst").exists());
    assert!(export_dir.join("espresso-cup.pes").exists());
    assert!(export_dir.join("espresso-cup.png").exists());
    assert!(export_dir.join("espresso-cup.pdf").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn compile_inspect_convert_and_render_work_end_to_end() {
    let dir = temp_dir("compile");
    let cfg = dir.join("cfg");
    let dst_path = dir.join("espresso.dst");
    let tmb_path = dir.join("espresso.tmb");
    let svg_path = dir.join("espresso.svg");
    let png_path = dir.join("espresso.png");

    // Compile showcase -> .dst with hoop, fabric, optimize
    let comp = cli_cmd(&cfg)
        .args([
            "compile",
            "showcase:espresso-cup",
            "--out",
            dst_path.to_str().unwrap(),
            "--hoop",
            "100x100",
            "--fabric",
            "indigo_denim",
            "--optimize",
        ])
        .output()
        .expect("run compile");
    assert!(
        comp.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&comp.stderr)
    );
    assert!(std::fs::metadata(&dst_path).unwrap().len() >= 512);

    // Compile showcase -> .tmb
    let comp_tmb = cli_cmd(&cfg)
        .args([
            "compile",
            "showcase:espresso-cup",
            "--out",
            tmb_path.to_str().unwrap(),
        ])
        .output()
        .expect("run compile tmb");
    assert!(comp_tmb.status.success());

    // Inspect JSON
    let insp = cli_cmd(&cfg)
        .args(["inspect", tmb_path.to_str().unwrap(), "--json"])
        .output()
        .expect("run inspect --json");
    assert!(
        insp.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&insp.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_slice(&insp.stdout).expect("parse inspect JSON");
    assert_eq!(report["format"], "tmb");
    assert!(report["stitch_count"].as_u64().unwrap() > 0);
    assert!(report["width_mm"].as_f64().unwrap() > 0.0);
    assert!(!report["color_stops"].as_array().unwrap().is_empty());

    // Inspect human-readable table
    let insp_txt = cli_cmd(&cfg)
        .args(["inspect", "showcase:espresso-cup"])
        .output()
        .expect("run inspect text");
    assert!(insp_txt.status.success());
    let text = String::from_utf8_lossy(&insp_txt.stdout);
    assert!(text.contains("Tambour Design Inspection"));
    assert!(text.contains("Color Stop Sequence"));

    // Convert .dst -> .svg
    let conv = cli_cmd(&cfg)
        .args([
            "convert",
            dst_path.to_str().unwrap(),
            "--out",
            svg_path.to_str().unwrap(),
        ])
        .output()
        .expect("run convert");
    assert!(
        conv.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&conv.stderr)
    );
    let svg_content = std::fs::read_to_string(&svg_path).expect("read svg");
    assert!(svg_content.contains("<svg"));

    // Render PNG preview
    let rend = cli_cmd(&cfg)
        .args([
            "render",
            "showcase:espresso-cup",
            "--out",
            png_path.to_str().unwrap(),
            "--width",
            "160",
            "--height",
            "160",
        ])
        .output()
        .expect("run render");
    assert!(
        rend.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&rend.stderr)
    );
    let png_bytes = std::fs::read(&png_path).expect("read png");
    assert_eq!(&png_bytes[..8], b"\x89PNG\r\n\x1a\n");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gated_commands_enforce_free_tier_limits_and_licence_requirement() {
    let dir = temp_dir("gates");
    let cfg = dir.join("cfg");

    // Oversized design (>100 mm hoop) fails free machine export
    let mut big_doc = TambourDocument::new("oversized", "Oversized Jacket Back");
    big_doc.hoop = HoopSpec::hoop_200x200();
    big_doc.objects.push(StitchObject {
        id: "big_rect".into(),
        name: "Big Fill".into(),
        thread_id: "t_navy".into(),
        visible: true,
        locked: false,
        group: None,
        geometry: ObjectGeometry::Fill {
            outer: BezierPath::rect(Point::new(0.0, 0.0), 140.0, 140.0),
            holes: Vec::new(),
            pattern: FillPattern::TatamiStandard,
        },
        params: StitchParams::fill_default(0.0),
    });
    let big_tmb = dir.join("oversized.tmb");
    std::fs::write(&big_tmb, big_doc.to_json_pretty().unwrap()).expect("write oversized.tmb");

    let comp_big = cli_cmd(&cfg)
        .args([
            "compile",
            big_tmb.to_str().unwrap(),
            "--out",
            dir.join("oversized.dst").to_str().unwrap(),
        ])
        .output()
        .expect("compile oversized");
    assert!(!comp_big.status.success());
    assert!(
        String::from_utf8_lossy(&comp_big.stderr).contains("Licence required"),
        "stderr: {}",
        String::from_utf8_lossy(&comp_big.stderr)
    );

    // PDF run sheet gated
    let sheet = cli_cmd(&cfg)
        .args([
            "sheet",
            "showcase:espresso-cup",
            "--out",
            dir.join("sheet.pdf").to_str().unwrap(),
        ])
        .output()
        .expect("run sheet");
    assert!(!sheet.status.success());
    assert!(String::from_utf8_lossy(&sheet.stderr).contains("Licence required"));

    // Split-hoop gated
    let split = cli_cmd(&cfg)
        .args([
            "split-hoop",
            big_tmb.to_str().unwrap(),
            "--hoop",
            "130x180",
            "--overlap",
            "15",
            "--out-dir",
            dir.join("split").to_str().unwrap(),
        ])
        .output()
        .expect("run split-hoop");
    assert!(!split.status.success());
    assert!(String::from_utf8_lossy(&split.stderr).contains("Licence required"));

    // Batch CLI gated
    let batch_in = dir.join("batch_in");
    std::fs::create_dir_all(&batch_in).unwrap();
    std::fs::copy(&big_tmb, batch_in.join("one.tmb")).unwrap();
    let batch = cli_cmd(&cfg)
        .args([
            "batch",
            batch_in.to_str().unwrap(),
            "--out-dir",
            dir.join("batch_out").to_str().unwrap(),
            "--format",
            "dst",
        ])
        .output()
        .expect("run batch");
    assert!(!batch.status.success());
    assert!(String::from_utf8_lossy(&batch.stderr).contains("Licence required"));

    // Autodigitize: PNG preview works free, .tmb export is gated
    let sample_png = dir.join("sunset.png");
    std::fs::write(
        &sample_png,
        tambour_autodigitize::generate_sample_sunset_png(),
    )
    .unwrap();

    let ad_png = cli_cmd(&cfg)
        .args([
            "autodigitize",
            sample_png.to_str().unwrap(),
            "--out",
            dir.join("ad_preview.png").to_str().unwrap(),
            "--colors",
            "4",
            "--width-mm",
            "80",
            "--brand",
            "madeira",
        ])
        .output()
        .expect("run autodigitize png");
    assert!(
        ad_png.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&ad_png.stderr)
    );

    let ad_tmb = cli_cmd(&cfg)
        .args([
            "autodigitize",
            sample_png.to_str().unwrap(),
            "--out",
            dir.join("ad_out.tmb").to_str().unwrap(),
        ])
        .output()
        .expect("run autodigitize tmb");
    assert!(!ad_tmb.status.success());
    assert!(String::from_utf8_lossy(&ad_tmb.stderr).contains("Licence required"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn licence_subcommands_handle_status_verify_install_and_remove() {
    let dir = temp_dir("licence");
    let cfg = dir.join("cfg");

    let status = cli_cmd(&cfg)
        .args(["licence", "status", "--json"])
        .output()
        .expect("run licence status");
    assert!(status.status.success());
    let val: serde_json::Value = serde_json::from_slice(&status.stdout).expect("parse status");
    assert_eq!(val["licensed"], false);
    assert_eq!(val["tier"], "free");

    let bad_verify = cli_cmd(&cfg)
        .args(["licence", "verify", "TMB1.invalid.signature"])
        .output()
        .expect("run licence verify");
    assert!(!bad_verify.status.success());

    let bad_install = cli_cmd(&cfg)
        .args(["licence", "install", "not-a-valid-key"])
        .output()
        .expect("run licence install");
    assert!(!bad_install.status.success());

    let rm = cli_cmd(&cfg)
        .args(["licence", "remove"])
        .output()
        .expect("run licence remove");
    assert!(rm.status.success());

    let _ = std::fs::remove_dir_all(&dir);
}
