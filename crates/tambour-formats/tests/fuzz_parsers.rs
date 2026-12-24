//! High-volume mutation & random hostile-input fuzzing harness across all 7 external parsers
//! (DST, PES, JEF, EXP, VP3, SVG, and TMB JSON). Run via:
//! `cargo test --release -p tambour-formats --test fuzz_parsers -- --ignored --nocapture`

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;
use tambour_formats::{decode_machine, encode_machine, import_svg_paths};
use tambour_model::*;

struct XorShift64(u64);
impl XorShift64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn next_usize(&mut self, max: usize) -> usize {
        if max == 0 {
            0
        } else {
            (self.next() as usize) % max
        }
    }
    fn fill(&mut self, buf: &mut [u8]) {
        for b in buf.iter_mut() {
            *b = self.next() as u8;
        }
    }
}

fn mutate(seed: &[u8], rng: &mut XorShift64) -> Vec<u8> {
    if seed.is_empty() || rng.next_usize(4) == 0 {
        let len = rng.next_usize(1024);
        let mut out = vec![0u8; len];
        rng.fill(&mut out);
        return out;
    }
    let mut out = seed.to_vec();
    match rng.next_usize(5) {
        0 => {
            // Truncate at random offset
            let cut = rng.next_usize(out.len());
            out.truncate(cut);
        }
        1 => {
            // Flip 1..16 random bytes
            let flips = 1 + rng.next_usize(16);
            for _ in 0..flips {
                let idx = rng.next_usize(out.len());
                out[idx] ^= (1u8 << (rng.next_usize(8) as u8)) | (rng.next() as u8);
            }
        }
        2 => {
            // Inject extreme header integers (0xFF, 0x7F, 0x00, 0x80)
            let pos = rng.next_usize(out.len());
            let pat = [0xFF, 0xFF, 0xFF, 0x7F, 0x80, 0x00, 0xFE, 0xB0];
            for (k, &b) in pat.iter().enumerate() {
                if pos + k < out.len() {
                    out[pos + k] = b;
                }
            }
        }
        3 => {
            // Splice / duplicate a slice
            let a = rng.next_usize(out.len());
            let len = rng.next_usize(64).min(out.len() - a);
            let slice = out[a..a + len].to_vec();
            let dst = rng.next_usize(out.len());
            out.splice(dst..dst, slice);
            out.truncate(4096);
        }
        _ => {
            // Random prefix + valid tail or vice versa
            let mut prefix = vec![0u8; rng.next_usize(64)];
            rng.fill(&mut prefix);
            prefix.extend_from_slice(&out[..out.len().min(768)]);
            out = prefix;
        }
    }
    out
}

fn seed_plan() -> CompiledPlan {
    let mut plan = CompiledPlan::empty("Fuzz Seed", HoopSpec::hoop_100x100(), FabricType::RawLinen);
    plan.stitches = vec![
        CompiledStitch::color_change(0.0, 0.0, 0),
        CompiledStitch::normal(0.0, 0.0, Some(0), false),
        CompiledStitch::normal(4.0, 0.0, Some(0), false),
        CompiledStitch::normal(4.0, 4.0, Some(0), false),
        CompiledStitch::jump(22.0, -14.0, Some(1)),
        CompiledStitch::color_change(22.0, -14.0, 1),
        CompiledStitch::normal(22.0, -14.0, Some(1), false),
        CompiledStitch::normal(25.0, -10.0, Some(1), false),
        CompiledStitch::trim(25.0, -10.0, Some(1)),
        CompiledStitch::end(25.0, -10.0),
    ];
    plan
}

fn run_fuzz_batch(iterations_per_parser: usize) {
    let start = Instant::now();
    let mut rng = XorShift64(0x9E37_79B9_7F4A_7C15);
    let plan = seed_plan();

    let formats = [
        MachineFormat::Dst,
        MachineFormat::Pes,
        MachineFormat::Jef,
        MachineFormat::Exp,
        MachineFormat::Vp3,
    ];
    let seeds: Vec<(MachineFormat, Vec<u8>)> = formats
        .iter()
        .map(|&f| (f, encode_machine(f, &plan).expect("seed encode")))
        .collect();

    let mut total_execs = 0usize;
    for (fmt, seed) in &seeds {
        for _ in 0..iterations_per_parser {
            let input = mutate(seed, &mut rng);
            let res = catch_unwind(AssertUnwindSafe(|| decode_machine(*fmt, &input)));
            assert!(
                res.is_ok(),
                "PANIC in {:?} decoder on {} bytes",
                fmt,
                input.len()
            );
            total_execs += 1;
        }
    }

    let svg_seed = b"<svg viewBox=\"0 0 100 100\"><path d=\"M 10 10 C 20 30 40 30 50 10 A 15 15 0 1 1 80 40 Z\" fill=\"#B03227\" stroke=\"#1B2A4A\" stroke-width=\"3\"/><circle cx=\"30\" cy=\"30\" r=\"12\" transform=\"rotate(35) scale(1.2)\"/></svg>";
    for _ in 0..(iterations_per_parser / 4) {
        let input = mutate(svg_seed, &mut rng);
        let text = String::from_utf8_lossy(&input);
        let res = catch_unwind(AssertUnwindSafe(|| import_svg_paths(&text, 80.0)));
        assert!(res.is_ok(), "PANIC in SVG parser on {} bytes", input.len());
        total_execs += 1;
    }

    let tmb_seed = TambourDocument::default()
        .to_json_pretty()
        .unwrap()
        .into_bytes();
    for _ in 0..(iterations_per_parser / 4) {
        let input = mutate(&tmb_seed, &mut rng);
        let text = String::from_utf8_lossy(&input);
        let res = catch_unwind(AssertUnwindSafe(|| TambourDocument::from_json(&text)));
        assert!(
            res.is_ok(),
            "PANIC in TMB JSON parser on {} bytes",
            input.len()
        );
        total_execs += 1;
    }

    let elapsed = start.elapsed();
    eprintln!(
        "Fuzz complete: {} hostile executions across DST/PES/JEF/EXP/VP3/SVG/TMB in {:.2}s (0 panics)",
        total_execs,
        elapsed.as_secs_f64()
    );
}

#[test]
fn hostile_fuzz_smoke_5500_execs() {
    run_fuzz_batch(1_000);
}

#[test]
#[ignore]
fn hostile_fuzz_deep_550k_execs() {
    run_fuzz_batch(100_000);
}
