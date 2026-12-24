//! Native command-line embroidery compiler, converter, inspector, renderer,
//! auto-digitizer, multi-hoop splitter, showcase exporter, and licence tool for Tambour.

use clap::{Parser, Subcommand};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tambour_model::*;

#[derive(Parser)]
#[command(
    name = "tambour",
    version,
    about = "Tambour machine embroidery digitizing, inspection, conversion, and production CLI"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Compile a .tmb project or showcase:<slug> into a machine format, vector, PNG, or PDF
    Compile {
        /// Path to a .tmb file or showcase:<slug>
        input: String,
        /// Output file path (.dst, .pes, .jef, .exp, .vp3, .svg, .png, .pdf, .tmb)
        #[arg(short, long)]
        out: PathBuf,
        /// Override target hoop (100x100, 130x180, 150_round, 160x260, 200x200, 360x260, or WxH mm)
        #[arg(long)]
        hoop: Option<String>,
        /// Apply fabric preset (raw_linen, indigo_denim, cream_felt, black_pique, duck_canvas, dark_velvet, cotton_twill, terry_towel)
        #[arg(long)]
        fabric: Option<String>,
        /// Optimize object stitch sequence to minimize jumps and color changes
        #[arg(long)]
        optimize: bool,
        /// Explicit TMB1 licence key (overrides TAMBOUR_LICENCE_KEY and installed key)
        #[arg(long)]
        licence: Option<String>,
    },

    /// Convert between machine formats (.dst/.pes/.jef/.exp/.vp3), .svg, .tmb, .png, and .pdf
    Convert {
        /// Input file (.dst, .pes, .jef, .exp, .vp3, .svg, .tmb, or showcase:<slug>)
        input: String,
        /// Output file (.dst, .pes, .jef, .exp, .vp3, .svg, .png, .pdf, .tmb)
        #[arg(short, long)]
        out: PathBuf,
        /// Explicit TMB1 licence key
        #[arg(long)]
        licence: Option<String>,
    },

    /// Inspect a .tmb or machine stitch file for stitch metrics, color stops, density, and warnings
    Inspect {
        /// Input file (.tmb, .dst, .pes, .jef, .exp, .vp3, .svg, or showcase:<slug>)
        file: String,
        /// Emit machine-readable JSON
        #[arg(long)]
        json: bool,
    },

    /// Render a 3D physical thread preview PNG from a .tmb or machine stitch file
    Render {
        /// Input file (.tmb, .dst, .pes, .jef, .exp, .vp3, .svg, or showcase:<slug>)
        file: String,
        /// Output PNG path
        #[arg(short, long)]
        out: PathBuf,
        /// Output image width in pixels
        #[arg(long, default_value_t = 1000)]
        width: u32,
        /// Output image height in pixels
        #[arg(long, default_value_t = 1000)]
        height: u32,
    },

    /// Generate a printable PDF operator run sheet with thread stops and stitch metrics
    Sheet {
        /// Input file (.tmb, .dst, .pes, .jef, .exp, .vp3, .svg, or showcase:<slug>)
        file: String,
        /// Output PDF path
        #[arg(short, long)]
        out: PathBuf,
        /// Explicit TMB1 licence key
        #[arg(long)]
        licence: Option<String>,
    },

    /// Auto-digitize a PNG, JPEG, or SVG image into a Tambour project or machine stitch file
    Autodigitize {
        /// Input artwork path (.png, .jpg, .jpeg, .svg)
        image: PathBuf,
        /// Output path (.tmb, .dst, .pes, .jef, .exp, .vp3, .svg, .png, .pdf)
        #[arg(short, long)]
        out: PathBuf,
        /// Maximum thread colors to quantize into
        #[arg(long, default_value_t = 6)]
        colors: usize,
        /// Target design width in millimeters
        #[arg(long = "width-mm", default_value_t = 85.0)]
        width_mm: f64,
        /// Thread catalog brand (madeira, brother, sulky, isacord, dmc, gutermann)
        #[arg(long, default_value = "madeira")]
        brand: String,
        /// Target fabric preset
        #[arg(long, default_value = "raw_linen")]
        fabric: String,
        /// Keep background color region instead of trimming it
        #[arg(long)]
        keep_background: bool,
        /// Add running-stitch outlines around quantized shapes
        #[arg(long)]
        outline: bool,
        /// Explicit TMB1 licence key
        #[arg(long)]
        licence: Option<String>,
    },

    /// Split an oversized design across multiple hoops with alignment registration marks
    SplitHoop {
        /// Input file (.tmb, .dst, .pes, .jef, .exp, .vp3, or showcase:<slug>)
        file: String,
        /// Target hoop size (e.g. 130x180, 100x100, 160x260, or WxH mm)
        #[arg(long, default_value = "130x180")]
        hoop: String,
        /// Overlap margin between adjacent hoop tiles in millimeters
        #[arg(long, default_value_t = 15.0)]
        overlap: f64,
        /// Directory where split tile files and split manifest will be written
        #[arg(long = "out-dir")]
        out_dir: PathBuf,
        /// Output stitch format for each tile (pes, dst, jef, exp, vp3, svg, png, pdf, tmb)
        #[arg(long, default_value = "pes")]
        format: String,
        /// Explicit TMB1 licence key
        #[arg(long)]
        licence: Option<String>,
    },

    /// List or batch-export built-in Tambour showcase projects and gallery manifest
    Showcase {
        /// Emit machine-readable JSON when listing
        #[arg(long)]
        json: bool,
        /// Export all built-in showcase projects and manifest.json into this directory
        #[arg(long = "export-all")]
        export_all: Option<PathBuf>,
        /// Comma-separated output formats for --export-all (tmb,dst,pes,jef,exp,vp3,png,pdf)
        #[arg(long, default_value = "tmb,dst,pes,jef,exp,vp3,png,pdf")]
        formats: String,
        /// Square pixel size for rendered PNG previews during --export-all
        #[arg(long = "png-size", default_value_t = 960)]
        png_size: u32,
    },

    /// Batch convert a directory of embroidery designs into a single output format
    Batch {
        /// Input directory containing .tmb, .dst, .pes, .jef, .exp, .vp3, or .svg files
        in_dir: PathBuf,
        /// Output directory
        #[arg(long = "out-dir")]
        out_dir: PathBuf,
        /// Target output format (pes, dst, jef, exp, vp3, png, svg, pdf, tmb)
        #[arg(long)]
        format: String,
        /// Explicit TMB1 licence key
        #[arg(long)]
        licence: Option<String>,
    },

    /// Inspect, install, verify, or remove an offline Ed25519 TMB1 licence key
    Licence {
        #[command(subcommand)]
        action: LicenceCmd,
    },
}

#[derive(Subcommand)]
enum LicenceCmd {
    /// Show the currently active licence status
    Status {
        /// Emit machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Verify and persist a TMB1 licence key in the user config directory
    Install {
        /// Full TMB1.<payload>.<signature> licence key
        key: String,
    },
    /// Verify a TMB1 licence key without modifying disk state
    Verify {
        /// Full TMB1.<payload>.<signature> licence key
        key: String,
        /// Emit machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Remove any persisted licence key from the user config directory
    Remove,
}

#[derive(Debug)]
struct InspectColorStop {
    stop_index: usize,
    code: String,
    brand: String,
    name: String,
    hex: String,
    stitches: usize,
    trims: usize,
    thread_m: f64,
}

impl InspectColorStop {
    fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "stop_index": self.stop_index,
            "code": self.code,
            "brand": self.brand,
            "name": self.name,
            "hex": self.hex,
            "stitches": self.stitches,
            "trims": self.trims,
            "thread_m": self.thread_m,
        })
    }
}

#[derive(Debug)]
struct InspectReport {
    source: String,
    title: String,
    format: String,
    hoop_id: String,
    hoop_name: String,
    fabric: String,
    stitch_count: usize,
    width_mm: f64,
    height_mm: f64,
    bounds: BBox,
    jump_count: usize,
    trim_count: usize,
    color_changes: usize,
    color_stop_count: usize,
    total_thread_m: f64,
    estimated_minutes_800spm: f64,
    estimated_time: String,
    max_density_per_mm2: f32,
    exceeds_hoop: bool,
    exceeds_free_tier: bool,
    color_stops: Vec<InspectColorStop>,
    hotspots: Vec<DensityHotspot>,
    warnings: Vec<DiagnosticWarning>,
}

impl InspectReport {
    fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "source": self.source,
            "title": self.title,
            "format": self.format,
            "hoop_id": self.hoop_id,
            "hoop_name": self.hoop_name,
            "fabric": self.fabric,
            "stitch_count": self.stitch_count,
            "width_mm": self.width_mm,
            "height_mm": self.height_mm,
            "bounds": self.bounds,
            "jump_count": self.jump_count,
            "trim_count": self.trim_count,
            "color_changes": self.color_changes,
            "color_stop_count": self.color_stop_count,
            "total_thread_m": self.total_thread_m,
            "estimated_minutes_800spm": self.estimated_minutes_800spm,
            "estimated_time": self.estimated_time,
            "max_density_per_mm2": self.max_density_per_mm2,
            "exceeds_hoop": self.exceeds_hoop,
            "exceeds_free_tier": self.exceeds_free_tier,
            "color_stops": self.color_stops.iter().map(InspectColorStop::to_json).collect::<Vec<_>>(),
            "hotspots": self.hotspots,
            "warnings": self.warnings,
        })
    }
}

#[derive(Debug)]
struct SplitTileRecord {
    index: usize,
    label: String,
    row: usize,
    col: usize,
    offset_x: f64,
    offset_y: f64,
    stitches: usize,
    registration_marks: Vec<Point>,
    file: String,
}

impl SplitTileRecord {
    fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "index": self.index,
            "label": self.label,
            "row": self.row,
            "col": self.col,
            "offset_x": self.offset_x,
            "offset_y": self.offset_y,
            "stitches": self.stitches,
            "registration_marks": self.registration_marks,
            "file": self.file,
        })
    }
}

fn main() {
    let cli = Cli::parse();
    if let Err(err) = run(cli) {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    match cli.cmd {
        Cmd::Compile {
            input,
            out,
            hoop,
            fabric,
            optimize,
            licence,
        } => cmd_compile(
            &input,
            &out,
            hoop.as_deref(),
            fabric.as_deref(),
            optimize,
            licence.as_deref(),
        ),
        Cmd::Convert {
            input,
            out,
            licence,
        } => cmd_convert(&input, &out, licence.as_deref()),
        Cmd::Inspect { file, json } => cmd_inspect(&file, json),
        Cmd::Render {
            file,
            out,
            width,
            height,
        } => cmd_render(&file, &out, width, height),
        Cmd::Sheet { file, out, licence } => cmd_sheet(&file, &out, licence.as_deref()),
        Cmd::Autodigitize {
            image,
            out,
            colors,
            width_mm,
            brand,
            fabric,
            keep_background,
            outline,
            licence,
        } => cmd_autodigitize(
            &image,
            &out,
            colors,
            width_mm,
            &brand,
            &fabric,
            keep_background,
            outline,
            licence.as_deref(),
        ),
        Cmd::SplitHoop {
            file,
            hoop,
            overlap,
            out_dir,
            format,
            licence,
        } => cmd_split_hoop(&file, &hoop, overlap, &out_dir, &format, licence.as_deref()),
        Cmd::Showcase {
            json,
            export_all,
            formats,
            png_size,
        } => cmd_showcase(json, export_all.as_deref(), &formats, png_size),
        Cmd::Batch {
            in_dir,
            out_dir,
            format,
            licence,
        } => cmd_batch(&in_dir, &out_dir, &format, licence.as_deref()),
        Cmd::Licence { action } => cmd_licence(action),
    }
}

fn resolve_licence(explicit_key: Option<&str>) -> LicenceStatus {
    let revoked = tambour_licence::load_cached_revoked();
    match explicit_key {
        Some(k) if !k.trim().is_empty() => tambour_licence::verify_builtin(k, &revoked),
        _ => tambour_licence::load_installed_licence(&revoked),
    }
}

fn enforce_gate(
    action: GatedAction,
    explicit_key: Option<&str>,
) -> Result<LicenceStatus, Box<dyn std::error::Error>> {
    let status = resolve_licence(explicit_key);
    if let Err(err) = tambour_licence::check_gate(action, &status) {
        if explicit_key.is_some_and(|k| !k.trim().is_empty()) && !status.reason.is_empty() {
            return Err(format!("{err} (Supplied licence key rejected: {})", status.reason).into());
        }
        return Err(err.into());
    }
    Ok(status)
}

fn enforce_format_gate(
    fmt: MachineFormat,
    plan: &CompiledPlan,
    explicit_key: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    if fmt.is_machine_binary() {
        enforce_gate(
            GatedAction::MachineExport {
                stitch_count: plan.metrics.total_stitches,
                width_mm: plan.metrics.width_mm.ceil().max(0.0) as u32,
                height_mm: plan.metrics.height_mm.ceil().max(0.0) as u32,
            },
            explicit_key,
        )?;
    } else if fmt == MachineFormat::Pdf {
        enforce_gate(GatedAction::PdfRunSheet, explicit_key)?;
    }
    Ok(())
}

fn parse_hoop(spec: &str) -> Result<HoopSpec, Box<dyn std::error::Error>> {
    let norm = spec.trim().to_ascii_lowercase().replace('-', "_");
    for h in HoopSpec::standard_hoops() {
        if h.id.to_ascii_lowercase() == norm {
            return Ok(h);
        }
    }
    if let Some((w_str, h_str)) = norm.split_once('x') {
        let width_mm: f64 = w_str
            .trim()
            .parse()
            .map_err(|_| format!("Invalid hoop specification '{spec}'"))?;
        let height_mm: f64 = h_str
            .trim()
            .parse()
            .map_err(|_| format!("Invalid hoop specification '{spec}'"))?;
        if !(10.0..=1000.0).contains(&width_mm) || !(10.0..=1000.0).contains(&height_mm) {
            return Err(format!("Custom hoop '{spec}' must be between 10 and 1000 mm").into());
        }
        return Ok(HoopSpec {
            id: format!("{}x{}", width_mm.round() as u32, height_mm.round() as u32),
            name: format!(
                "{} × {} mm (Custom)",
                width_mm.round() as u32,
                height_mm.round() as u32
            ),
            brand: "Custom".into(),
            width_mm,
            height_mm,
            corner_radius_mm: 12.0,
            shape: HoopShape::RoundedRect,
        });
    }
    Err(format!(
        "Unknown hoop '{spec}'. Standard hoops: 100x100, 130x180, 150_round, 160x260, 200x200, 360x260, or WxH in mm."
    )
    .into())
}

fn parse_fabric(name: &str) -> Result<FabricType, Box<dyn std::error::Error>> {
    match name.trim().to_ascii_lowercase().replace('-', "_").as_str() {
        "raw_linen" | "linen" => Ok(FabricType::RawLinen),
        "indigo_denim" | "denim" => Ok(FabricType::IndigoDenim),
        "cream_felt" | "wool_felt" | "felt" => Ok(FabricType::CreamFelt),
        "black_pique" | "pique" | "polo" => Ok(FabricType::BlackPique),
        "duck_canvas" | "canvas" => Ok(FabricType::DuckCanvas),
        "dark_velvet" | "velvet" => Ok(FabricType::DarkVelvet),
        "cotton_twill" | "twill" => Ok(FabricType::CottonTwill),
        "terry_towel" | "towel" | "terry" => Ok(FabricType::TerryTowel),
        _ => Err(format!(
            "Unknown fabric '{name}'. Valid presets: raw_linen, indigo_denim, cream_felt, black_pique, duck_canvas, dark_velvet, cotton_twill, terry_towel."
        )
        .into()),
    }
}

fn fabric_slug(fabric: FabricType) -> &'static str {
    match fabric {
        FabricType::RawLinen => "raw_linen",
        FabricType::IndigoDenim => "indigo_denim",
        FabricType::CreamFelt => "cream_felt",
        FabricType::BlackPique => "black_pique",
        FabricType::DuckCanvas => "duck_canvas",
        FabricType::DarkVelvet => "dark_velvet",
        FabricType::CottonTwill => "cotton_twill",
        FabricType::TerryTowel => "terry_towel",
    }
}

fn parse_brand(name: &str) -> Result<ThreadBrand, Box<dyn std::error::Error>> {
    match name.trim().to_ascii_lowercase().replace('-', "_").as_str() {
        "madeira" | "madeira_rayon_40" => Ok(ThreadBrand::MadeiraRayon40),
        "brother" | "brother_embroidery" => Ok(ThreadBrand::BrotherEmbroidery),
        "sulky" | "sulky_rayon" => Ok(ThreadBrand::SulkyRayon),
        "isacord" | "isacord_poly" => Ok(ThreadBrand::IsacordPoly),
        "dmc" | "dmc_cotton" => Ok(ThreadBrand::DmcCotton),
        "gutermann" | "guetermann" => Ok(ThreadBrand::Gutermann),
        "custom" => Ok(ThreadBrand::Custom),
        _ => Err(format!(
            "Unknown thread brand '{name}'. Valid brands: madeira, brother, sulky, isacord, dmc, gutermann."
        )
        .into()),
    }
}

fn format_from_path(path: &Path) -> Result<MachineFormat, Box<dyn std::error::Error>> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("Output path '{}' has no file extension", path.display()))?;
    MachineFormat::from_extension(ext)
        .ok_or_else(|| format!("Unsupported format extension '.{ext}'").into())
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

fn encode_plan_or_doc(
    fmt: MachineFormat,
    plan: &CompiledPlan,
    doc: Option<&TambourDocument>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    match fmt {
        MachineFormat::Tmb => {
            let owned;
            let d = match doc {
                Some(existing) => existing,
                None => {
                    owned = tambour_formats::plan_to_document(plan);
                    &owned
                }
            };
            Ok(d.to_json_pretty()?.into_bytes())
        }
        other => Ok(tambour_formats::encode_machine(other, plan)?),
    }
}

struct LoadedDesign {
    doc: Option<TambourDocument>,
    plan: CompiledPlan,
    source_format: String,
}

fn load_design(input: &str) -> Result<LoadedDesign, Box<dyn std::error::Error>> {
    if let Some(slug) = input.strip_prefix("showcase:") {
        let doc = tambour_lettering::showcase_document(slug)
            .ok_or_else(|| format!("Unknown showcase slug: '{slug}'"))?;
        let plan = tambour_engine::compile_document(&doc)?;
        return Ok(LoadedDesign {
            doc: Some(doc),
            plan,
            source_format: "tmb (showcase)".into(),
        });
    }
    let path = Path::new(input);
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let fmt = MachineFormat::from_extension(&ext)
        .ok_or_else(|| format!("Unsupported input extension '.{ext}' for '{input}'"))?;

    match fmt {
        MachineFormat::Tmb => {
            let raw = std::fs::read_to_string(path)?;
            let doc = TambourDocument::from_json(&raw)?;
            let plan = tambour_engine::compile_document(&doc)?;
            Ok(LoadedDesign {
                doc: Some(doc),
                plan,
                source_format: "tmb".into(),
            })
        }
        MachineFormat::Svg => {
            let svg = std::fs::read_to_string(path)?;
            let doc = tambour_formats::import_svg_paths(&svg, 90.0)?;
            let plan = tambour_engine::compile_document(&doc)?;
            Ok(LoadedDesign {
                doc: Some(doc),
                plan,
                source_format: "svg".into(),
            })
        }
        other if other.is_machine_binary() => {
            let bytes = std::fs::read(path)?;
            let mut plan = tambour_formats::decode_machine(other, &bytes)?;
            if plan.metrics.total_stitches == 0 && !plan.stitches.is_empty() {
                tambour_engine::analyze_density(&mut plan);
            }
            Ok(LoadedDesign {
                doc: None,
                plan,
                source_format: other.extension().to_string(),
            })
        }
        _ => Err(format!("Cannot read stitch data from '.{ext}' file '{input}'").into()),
    }
}

fn format_minutes(minutes: f64) -> String {
    let total_secs = (minutes.max(0.0) * 60.0).round() as u64;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    if mins == 0 {
        format!("{secs}s")
    } else {
        format!("{mins}m {secs:02}s")
    }
}

fn derive_color_stops(plan: &CompiledPlan) -> Vec<InspectColorStop> {
    if !plan.color_stops.is_empty() {
        return plan
            .color_stops
            .iter()
            .map(|cs| InspectColorStop {
                stop_index: cs.stop_index,
                code: cs.thread.code.clone(),
                brand: cs.thread.brand.display_name().into(),
                name: cs.thread.name.clone(),
                hex: cs.thread.hex.clone(),
                stitches: cs.stitch_count,
                trims: cs.trim_count,
                thread_m: round2(cs.thread_length_m),
            })
            .collect();
    }

    let fallback_thread = ThreadColor::default_palette()
        .into_iter()
        .next()
        .unwrap_or_else(|| ThreadColor::from_rgb("t_default", "Thread 1", 27, 42, 74));

    let mut stops: Vec<(usize, usize, usize, f64)> = Vec::new();
    let mut current_thread: Option<usize> = None;
    let mut prev_pt: Option<Point> = None;

    for s in &plan.stitches {
        match s.op {
            StitchOp::ColorChange { thread_index } => {
                stops.push((thread_index, 0, 0, 0.0));
                current_thread = Some(thread_index);
                prev_pt = Some(s.point());
            }
            StitchOp::Normal => {
                if current_thread.is_none() {
                    stops.push((0, 0, 0, 0.0));
                    current_thread = Some(0);
                }
                if let Some(last) = stops.last_mut() {
                    last.1 += 1;
                    if let Some(pr) = prev_pt {
                        last.3 += pr.dist(s.point());
                    }
                }
                prev_pt = Some(s.point());
            }
            StitchOp::Trim => {
                if let Some(last) = stops.last_mut() {
                    last.2 += 1;
                }
            }
            StitchOp::Jump => {
                prev_pt = Some(s.point());
            }
            StitchOp::Stop | StitchOp::End => {}
        }
    }

    stops
        .into_iter()
        .enumerate()
        .filter(|(_, (_, count, _, _))| *count > 0)
        .map(|(idx, (t_idx, stitches, trims, len_mm))| {
            let thread = plan
                .palette
                .get(t_idx)
                .or_else(|| plan.palette.first())
                .unwrap_or(&fallback_thread);
            InspectColorStop {
                stop_index: idx + 1,
                code: thread.code.clone(),
                brand: thread.brand.display_name().into(),
                name: thread.name.clone(),
                hex: thread.hex.clone(),
                stitches,
                trims,
                thread_m: round2((len_mm / 1000.0) * 1.18),
            }
        })
        .collect()
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn cmd_compile(
    input: &str,
    out: &Path,
    hoop_opt: Option<&str>,
    fabric_opt: Option<&str>,
    optimize: bool,
    licence_key: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut doc = if let Some(slug) = input.strip_prefix("showcase:") {
        tambour_lettering::showcase_document(slug)
            .ok_or_else(|| format!("Unknown showcase slug: '{slug}'"))?
    } else {
        let raw = std::fs::read_to_string(input)?;
        TambourDocument::from_json(&raw)?
    };

    if let Some(h) = hoop_opt {
        doc.hoop = parse_hoop(h)?;
    }
    if let Some(f) = fabric_opt {
        let fabric = parse_fabric(f)?;
        tambour_engine::apply_fabric_preset(&mut doc, fabric);
    }
    if optimize {
        doc = tambour_engine::optimize_sequence(&doc);
    }

    let plan = tambour_engine::compile_document(&doc)?;
    let out_fmt = format_from_path(out)?;
    enforce_format_gate(out_fmt, &plan, licence_key)?;

    let bytes = encode_plan_or_doc(out_fmt, &plan, Some(&doc))?;
    write_bytes(out, &bytes)?;

    let stops = derive_color_stops(&plan);
    println!(
        "Compiled '{}' -> {} ({} stitches, {:.1}x{:.1} mm, {} stops, {:.1} m thread, est. {} at 800 SPM)",
        doc.title,
        out.display(),
        plan.metrics.total_stitches,
        plan.metrics.width_mm,
        plan.metrics.height_mm,
        stops.len().max(1),
        plan.metrics.total_thread_m,
        format_minutes(plan.metrics.estimated_minutes_800spm)
    );
    Ok(())
}

fn cmd_convert(
    input: &str,
    out: &Path,
    licence_key: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let loaded = load_design(input)?;
    let out_fmt = format_from_path(out)?;
    enforce_format_gate(out_fmt, &loaded.plan, licence_key)?;

    let bytes = encode_plan_or_doc(out_fmt, &loaded.plan, loaded.doc.as_ref())?;
    write_bytes(out, &bytes)?;

    println!(
        "Converted {} ({}) -> {} ({} stitches, {:.1}x{:.1} mm)",
        input,
        loaded.source_format,
        out.display(),
        loaded.plan.metrics.total_stitches,
        loaded.plan.metrics.width_mm,
        loaded.plan.metrics.height_mm
    );
    Ok(())
}

fn cmd_inspect(file: &str, json_out: bool) -> Result<(), Box<dyn std::error::Error>> {
    let loaded = load_design(file)?;
    let plan = &loaded.plan;
    let stops = derive_color_stops(plan);
    let report = InspectReport {
        source: file.to_string(),
        title: plan.title.clone(),
        format: loaded.source_format,
        hoop_id: plan.hoop.id.clone(),
        hoop_name: plan.hoop.name.clone(),
        fabric: plan.fabric.preset().name,
        stitch_count: plan.metrics.total_stitches,
        width_mm: round1(plan.metrics.width_mm),
        height_mm: round1(plan.metrics.height_mm),
        bounds: plan.metrics.bounds,
        jump_count: plan.metrics.jump_count,
        trim_count: plan.metrics.trim_count,
        color_changes: plan.metrics.color_changes,
        color_stop_count: stops.len(),
        total_thread_m: round2(plan.metrics.total_thread_m),
        estimated_minutes_800spm: round2(plan.metrics.estimated_minutes_800spm),
        estimated_time: format_minutes(plan.metrics.estimated_minutes_800spm),
        max_density_per_mm2: plan.metrics.max_density_per_mm2,
        exceeds_hoop: plan.metrics.exceeds_hoop,
        exceeds_free_tier: plan.metrics.exceeds_free_tier,
        color_stops: stops,
        hotspots: plan.hotspots.clone(),
        warnings: plan.warnings.clone(),
    };

    if json_out {
        println!("{}", serde_json::to_string_pretty(&report.to_json())?);
        return Ok(());
    }

    println!("Tambour Design Inspection — {}", report.title);
    println!("────────────────────────────────────────────────────────────────");
    println!("{:<18} {}", "Source:", report.source);
    println!("{:<18} {}", "Format:", report.format);
    println!("{:<18} {}", "Hoop:", report.hoop_name);
    println!("{:<18} {}", "Fabric:", report.fabric);
    println!("{:<18} {}", "Stitches:", report.stitch_count);
    println!(
        "{:<18} {:.1} × {:.1} mm (x: {:.1}..{:.1}, y: {:.1}..{:.1})",
        "Dimensions:",
        report.width_mm,
        report.height_mm,
        report.bounds.min_x,
        report.bounds.max_x,
        report.bounds.min_y,
        report.bounds.max_y
    );
    println!(
        "{:<18} {} trims, {} jumps, {} color stops",
        "Machine ops:", report.trim_count, report.jump_count, report.color_stop_count
    );
    println!(
        "{:<18} {:.2} m (~{} at 800 SPM)",
        "Thread & time:", report.total_thread_m, report.estimated_time
    );
    println!(
        "{:<18} {:.1} penetrations/mm²",
        "Peak density:", report.max_density_per_mm2
    );
    println!(
        "{:<18} {}",
        "Hoop check:",
        if report.exceeds_hoop {
            "EXCEEDS SELECTED HOOP"
        } else {
            "Fits cleanly inside hoop"
        }
    );
    println!(
        "{:<18} {}",
        "Tier eligibility:",
        if report.exceeds_free_tier {
            "Studio / Shop licence required for machine export"
        } else {
            "Free tier eligible (<= 5,000 stitches, <= 100x100 mm)"
        }
    );

    if !report.color_stops.is_empty() {
        println!("\nColor Stop Sequence:");
        println!(
            "  {:<5} {:<8} {:<20} {:<10} {:>8} {:>8}",
            "Stop", "Code", "Thread", "Hex", "Stitches", "Thread"
        );
        for cs in &report.color_stops {
            println!(
                "  {:<5} {:<8} {:<20} {:<10} {:>8} {:>6.2} m",
                cs.stop_index, cs.code, cs.name, cs.hex, cs.stitches, cs.thread_m
            );
        }
    }

    if !report.hotspots.is_empty() {
        println!("\nDensity Hotspots ({}):", report.hotspots.len());
        for hs in report.hotspots.iter().take(10) {
            println!(
                "  [{:?}] ({:.1}, {:.1}) mm — {:.1} penetrations/mm²",
                hs.severity, hs.x, hs.y, hs.penetrations_per_mm2
            );
        }
    }

    if !report.warnings.is_empty() {
        println!("\nDiagnostics ({}):", report.warnings.len());
        for w in &report.warnings {
            println!("  [{:?}] {}: {}", w.severity, w.code, w.message);
        }
    }

    Ok(())
}

fn cmd_render(
    file: &str,
    out: &Path,
    width: u32,
    height: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let loaded = load_design(file)?;
    let png = tambour_formats::render_preview_png(&loaded.plan, width, height)?;
    write_bytes(out, &png)?;
    println!(
        "Rendered '{}' -> {} ({}x{} px, {} stitches)",
        loaded.plan.title,
        out.display(),
        width,
        height,
        loaded.plan.metrics.total_stitches
    );
    Ok(())
}

fn cmd_sheet(
    file: &str,
    out: &Path,
    licence_key: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    enforce_gate(GatedAction::PdfRunSheet, licence_key)?;
    let loaded = load_design(file)?;
    let pdf = tambour_formats::render_operator_pdf(&loaded.plan)?;
    write_bytes(out, &pdf)?;
    println!(
        "Saved operator run sheet '{}' -> {} ({} bytes)",
        loaded.plan.title,
        out.display(),
        pdf.len()
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn cmd_autodigitize(
    image: &Path,
    out: &Path,
    colors: usize,
    width_mm: f64,
    brand_str: &str,
    fabric_str: &str,
    keep_background: bool,
    outline: bool,
    licence_key: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let out_fmt = format_from_path(out)?;
    // PNG preview is allowed free so makers can inspect results before purchasing.
    if out_fmt != MachineFormat::Png {
        enforce_gate(GatedAction::AutoDigitizeExport, licence_key)?;
    }

    let brand = parse_brand(brand_str)?;
    let fabric = parse_fabric(fabric_str)?;
    let opts = AutoDigitizeOptions {
        max_colors: colors.clamp(1, 24),
        target_width_mm: width_mm.clamp(15.0, 360.0),
        brand,
        remove_background: !keep_background,
        fabric,
        include_outline: outline,
        ..AutoDigitizeOptions::default()
    };

    let ext = image
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let doc = if ext == "svg" {
        let svg_text = std::fs::read_to_string(image)?;
        tambour_autodigitize::auto_digitize_svg(&svg_text, &opts)?
    } else {
        let bytes = std::fs::read(image)?;
        tambour_autodigitize::auto_digitize_image_bytes(&bytes, &opts)?
    };

    let plan = tambour_engine::compile_document(&doc)?;
    let bytes = encode_plan_or_doc(out_fmt, &plan, Some(&doc))?;
    write_bytes(out, &bytes)?;

    println!(
        "Auto-digitized {} -> {} ({} objects, {} stitches, {:.1}x{:.1} mm, {})",
        image.display(),
        out.display(),
        doc.objects.len(),
        plan.metrics.total_stitches,
        plan.metrics.width_mm,
        plan.metrics.height_mm,
        brand.display_name()
    );
    Ok(())
}

fn cmd_split_hoop(
    file: &str,
    hoop_str: &str,
    overlap_mm: f64,
    out_dir: &Path,
    format_str: &str,
    licence_key: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    enforce_gate(GatedAction::MultiHoopSplit, licence_key)?;
    let target_hoop = parse_hoop(hoop_str)?;
    let out_fmt = MachineFormat::from_extension(format_str)
        .ok_or_else(|| format!("Unsupported tile output format: '{format_str}'"))?;
    let loaded = load_design(file)?;
    let tiles = tambour_engine::split_multi_hoop(&loaded.plan, &target_hoop, overlap_mm)?;

    std::fs::create_dir_all(out_dir)?;
    let stem = Path::new(file)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("design")
        .trim_start_matches("showcase:");

    let mut records = Vec::with_capacity(tiles.len());
    for (idx, tile) in tiles.iter().enumerate() {
        let filename = format!("{stem}_tile_{:02}.{}", idx + 1, out_fmt.extension());
        let tile_path = out_dir.join(&filename);
        let bytes = encode_plan_or_doc(out_fmt, &tile.plan, None)?;
        write_bytes(&tile_path, &bytes)?;
        records.push(SplitTileRecord {
            index: tile.index,
            label: tile.label.clone(),
            row: tile.row,
            col: tile.col,
            offset_x: round1(tile.offset_x),
            offset_y: round1(tile.offset_y),
            stitches: tile.plan.metrics.total_stitches,
            registration_marks: tile.registration_marks.clone(),
            file: filename,
        });
    }

    let manifest_json = serde_json::json!({
        "source": file,
        "title": loaded.plan.title,
        "target_hoop": target_hoop.id,
        "overlap_mm": overlap_mm,
        "format": out_fmt.extension(),
        "tiles": records.iter().map(SplitTileRecord::to_json).collect::<Vec<_>>(),
    });
    let manifest_path = out_dir.join(format!("{stem}_split_manifest.json"));
    write_bytes(
        &manifest_path,
        serde_json::to_string_pretty(&manifest_json)?.as_bytes(),
    )?;

    println!(
        "Split '{}' into {} hoop tiles ({}) in {}",
        loaded.plan.title,
        records.len(),
        target_hoop.name,
        out_dir.display()
    );
    for t in &records {
        println!(
            "  {} [r{}, c{}] offset=({:.1}, {:.1}) mm, {} stitches, {} alignment marks -> {}",
            t.label,
            t.row,
            t.col,
            t.offset_x,
            t.offset_y,
            t.stitches,
            t.registration_marks.len(),
            t.file
        );
    }
    Ok(())
}

fn cmd_showcase(
    json_out: bool,
    export_all: Option<&Path>,
    formats_csv: &str,
    png_size: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let entries = tambour_lettering::list_showcase();
    let Some(out_dir) = export_all else {
        if json_out {
            println!("{}", serde_json::to_string_pretty(&entries)?);
        } else {
            println!(
                "{:<22} {:<5} {:<8} {:<18} TITLE",
                "SLUG", "MS", "TIER", "CATEGORY"
            );
            for e in &entries {
                println!(
                    "{:<22} {:<5} {:<8} {:<18} {}",
                    e.slug,
                    e.milestone,
                    if e.free_tier { "free" } else { "studio" },
                    e.category,
                    e.title
                );
            }
        }
        return Ok(());
    };

    let mut formats = Vec::new();
    for tok in formats_csv
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let fmt = MachineFormat::from_extension(tok)
            .ok_or_else(|| format!("Unsupported format '{tok}' in --formats"))?;
        if !formats.contains(&fmt) {
            formats.push(fmt);
        }
    }
    if formats.is_empty() {
        return Err("At least one format must be specified in --formats".into());
    }

    std::fs::create_dir_all(out_dir)?;
    let mut items = Vec::with_capacity(entries.len());

    for entry in entries {
        let Some(doc) = tambour_lettering::showcase_document(&entry.slug) else {
            continue;
        };
        let plan = tambour_engine::compile_document(&doc)?;
        let mut files = BTreeMap::new();
        for &fmt in &formats {
            let filename = format!("{}.{}", entry.slug, fmt.extension());
            let path = out_dir.join(&filename);
            let bytes = match fmt {
                MachineFormat::Png => {
                    tambour_formats::render_preview_png(&plan, png_size, png_size)?
                }
                other => encode_plan_or_doc(other, &plan, Some(&doc))?,
            };
            write_bytes(&path, &bytes)?;
            files.insert(fmt.extension().to_string(), filename);
        }

        let stops: Vec<serde_json::Value> = derive_color_stops(&plan)
            .into_iter()
            .map(|cs| {
                serde_json::json!({
                    "code": cs.code,
                    "brand": cs.brand,
                    "name": cs.name,
                    "hex": cs.hex,
                    "stitches": cs.stitches,
                    "thread_m": cs.thread_m,
                })
            })
            .collect();

        items.push(serde_json::json!({
            "slug": entry.slug,
            "title": entry.title,
            "category": entry.category,
            "milestone": entry.milestone,
            "summary": entry.summary,
            "free_tier": !plan.metrics.exceeds_free_tier,
            "stitches": plan.metrics.total_stitches,
            "width_mm": round1(plan.metrics.width_mm),
            "height_mm": round1(plan.metrics.height_mm),
            "hoop_id": plan.hoop.id,
            "hoop_name": plan.hoop.name,
            "fabric": fabric_slug(plan.fabric),
            "fabric_name": plan.fabric.preset().name,
            "trim_count": plan.metrics.trim_count,
            "jump_count": plan.metrics.jump_count,
            "thread_m": round2(plan.metrics.total_thread_m),
            "estimated_minutes": round2(plan.metrics.estimated_minutes_800spm),
            "estimated_time": format_minutes(plan.metrics.estimated_minutes_800spm),
            "color_stops": stops,
            "files": files,
        }));
    }

    let count = items.len();
    let manifest = serde_json::json!({
        "count": count,
        "items": items,
    });
    let manifest_path = out_dir.join("manifest.json");
    write_bytes(
        &manifest_path,
        serde_json::to_string_pretty(&manifest)?.as_bytes(),
    )?;

    if json_out {
        println!("{}", serde_json::to_string_pretty(&manifest)?);
    } else {
        println!(
            "Exported {} showcase projects ({} formats each) and {} to {}",
            count,
            formats.len(),
            manifest_path.display(),
            out_dir.display()
        );
    }
    Ok(())
}

fn cmd_batch(
    in_dir: &Path,
    out_dir: &Path,
    format_str: &str,
    licence_key: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    enforce_gate(GatedAction::BatchCli, licence_key)?;
    let out_fmt = MachineFormat::from_extension(format_str)
        .ok_or_else(|| format!("Unsupported batch output format: '{format_str}'"))?;
    if !in_dir.is_dir() {
        return Err(format!("Input directory does not exist: {}", in_dir.display()).into());
    }
    std::fs::create_dir_all(out_dir)?;

    let mut inputs: Vec<PathBuf> = std::fs::read_dir(in_dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .and_then(MachineFormat::from_extension)
                    .is_some_and(|f| {
                        f.is_machine_binary()
                            || matches!(f, MachineFormat::Tmb | MachineFormat::Svg)
                    })
        })
        .collect();
    inputs.sort();

    if inputs.is_empty() {
        return Err(format!(
            "No supported embroidery files found in {}",
            in_dir.display()
        )
        .into());
    }

    let mut converted = 0usize;
    for path in &inputs {
        let input_str = path.to_string_lossy();
        let loaded = load_design(&input_str)?;
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("design");
        let out_path = out_dir.join(format!("{stem}.{}", out_fmt.extension()));
        let bytes = encode_plan_or_doc(out_fmt, &loaded.plan, loaded.doc.as_ref())?;
        write_bytes(&out_path, &bytes)?;
        converted += 1;
    }

    println!(
        "Batch converted {converted} files from {} -> {} (.{})",
        in_dir.display(),
        out_dir.display(),
        out_fmt.extension()
    );
    Ok(())
}

fn cmd_licence(action: LicenceCmd) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        LicenceCmd::Status { json } => {
            let revoked = tambour_licence::load_cached_revoked();
            let status = tambour_licence::load_installed_licence(&revoked);
            if json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else if status.licensed {
                println!(
                    "Tambour Licence: ACTIVE ({:?}, {} seat(s))",
                    status.tier, status.seats
                );
                println!("  Licence ID:  {}", status.id);
                println!("  Licensed to: {}", status.licensed_to);
                println!("  Issued:      {}", status.issued);
                if let Some(p) = tambour_licence::default_licence_path() {
                    println!("  Key file:    {}", p.display());
                }
            } else {
                println!(
                    "Tambour Licence: FREE TIER (up to {FREE_TIER_MAX_STITCHES} stitches, 100x100 mm hoop)"
                );
                if !status.reason.is_empty() {
                    println!("  Note:        {}", status.reason);
                }
                if let Some(p) = tambour_licence::default_licence_path() {
                    println!("  Key file:    {} (not active)", p.display());
                }
            }
            Ok(())
        }
        LicenceCmd::Install { key } => {
            let status = tambour_licence::install_licence(&key)?;
            println!(
                "Installed {:?} licence ({} seat(s), id {}, issued {})",
                status.tier, status.seats, status.id, status.issued
            );
            if let Some(p) = tambour_licence::default_licence_path() {
                println!("Saved to {}", p.display());
            }
            Ok(())
        }
        LicenceCmd::Verify { key, json } => {
            let revoked = tambour_licence::load_cached_revoked();
            let status = tambour_licence::verify_builtin(&key, &revoked);
            if json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else if status.licensed {
                println!(
                    "Valid {:?} licence ({} seat(s), id {}, licensed to {}, issued {})",
                    status.tier, status.seats, status.id, status.licensed_to, status.issued
                );
            } else {
                eprintln!("Invalid licence key: {}", status.reason);
            }
            if !status.licensed {
                return Err(status.reason.into());
            }
            Ok(())
        }
        LicenceCmd::Remove => {
            tambour_licence::remove_licence()?;
            println!("Removed installed Tambour licence key.");
            Ok(())
        }
    }
}
