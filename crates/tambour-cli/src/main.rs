//! Walking skeleton CLI for Tambour (deepened by Stream E).

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tambour_model::*;

#[derive(Parser)]
#[command(
    name = "tambour",
    version,
    about = "Tambour machine embroidery digitizing CLI"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Compile a showcase piece or .tmb file into a machine format or preview PNG
    Compile {
        /// Path to .tmb file or showcase:<slug>
        input: String,
        /// Output file path (.dst, .pes, .jef, .exp, .vp3, .svg, .png, .pdf)
        #[arg(short, long)]
        out: PathBuf,
    },
    /// List built-in showcase projects
    Showcase,
    /// Verify or inspect a licence key
    Licence {
        #[arg(long)]
        verify: Option<String>,
    },
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Showcase => {
            for entry in tambour_lettering::list_showcase() {
                println!("{}\t{}\t{}", entry.slug, entry.milestone, entry.title);
            }
        }
        Cmd::Compile { input, out } => {
            let doc = if let Some(slug) = input.strip_prefix("showcase:") {
                tambour_lettering::showcase_document(slug)
                    .ok_or_else(|| format!("Unknown showcase: {slug}"))?
            } else {
                let raw = std::fs::read_to_string(&input)?;
                TambourDocument::from_json(&raw)?
            };
            let plan = tambour_engine::compile_document(&doc)?;
            let ext = out.extension().and_then(|s| s.to_str()).unwrap_or("dst");
            let fmt = MachineFormat::from_extension(ext)
                .ok_or_else(|| format!("Unsupported output extension: {ext}"))?;
            let bytes = tambour_formats::encode_machine(fmt, &plan)?;
            if let Some(p) = out.parent()
                && !p.as_os_str().is_empty()
            {
                std::fs::create_dir_all(p)?;
            }
            std::fs::write(&out, bytes)?;
            println!(
                "Compiled {} -> {} ({} stitches, {:.1}x{:.1} mm)",
                doc.title,
                out.display(),
                plan.metrics.total_stitches,
                plan.metrics.width_mm,
                plan.metrics.height_mm
            );
        }
        Cmd::Licence { verify } => {
            let status = match verify {
                Some(k) => tambour_licence::verify_builtin(&k, &[]),
                None => tambour_licence::load_installed_licence(&[]),
            };
            println!("{}", serde_json::to_string_pretty(&status)?);
        }
    }
    Ok(())
}
