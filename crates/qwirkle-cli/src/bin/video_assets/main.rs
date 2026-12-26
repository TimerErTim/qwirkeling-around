//! Transparent VP9 WebM motion-graphics generator for the Qwirkle video & blog post.

mod canvas;
mod easing;
mod encoder;
mod font;
mod scenes_experiment;
mod scenes_hud;
mod scenes_knobs;
mod scenes_rules;
mod scenes_solver;
mod scenes_wfc;

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Result;
use clap::Parser;
use tiny_skia::Pixmap;

use encoder::{ClipRecord, ClipSpec, encode_clip_webm};
use font::FontSet;
use scenes_experiment::ExperimentData;
use scenes_hud::HudScene;
use scenes_knobs::{KnobAssets, KnobScene};
use scenes_rules::RuleScene;
use scenes_solver::{SolverAssets, SolverScene};
use scenes_wfc::{WfcAssets, WfcScene};

#[derive(Parser, Debug)]
#[command(
    name = "video_assets",
    about = "Render transparent VP9-alpha (.webm) neobrutalist animation clips for video editing"
)]
struct Args {
    /// Output directory for chapter subdirectories, previews, and catalog files.
    #[arg(long, default_value = "out/video_assets")]
    out_dir: PathBuf,
    /// Path to swap experiment `results.json`.
    #[arg(long, default_value = "docs/experiments/swap_threshold/results.json")]
    results_json: PathBuf,
    /// Only render clips whose `<chapter>/<filename>` or `id` contains this substring.
    #[arg(long)]
    only: Option<String>,
    /// Print matching clip catalog and exit without rendering.
    #[arg(long)]
    list: bool,
    /// Concurrent ffmpeg encoder jobs.
    #[arg(long, default_value_t = 3)]
    jobs: usize,
    /// Skip ffprobe alpha verification after encoding.
    #[arg(long)]
    no_verify: bool,
}

enum SceneKind {
    Rule(RuleScene),
    Solver(SolverScene),
    Knob(KnobScene),
    Wfc(WfcScene),
    Exp(scenes_experiment::ExpScene),
    Hud(HudScene),
}

struct ClipEntry {
    spec: ClipSpec,
    scene: SceneKind,
}

fn all_clips() -> Vec<ClipEntry> {
    let mut out = Vec::new();
    for (spec, s) in scenes_rules::clips() {
        out.push(ClipEntry {
            spec,
            scene: SceneKind::Rule(s),
        });
    }
    for (spec, s) in scenes_solver::clips() {
        out.push(ClipEntry {
            spec,
            scene: SceneKind::Solver(s),
        });
    }
    for (spec, s) in scenes_knobs::clips() {
        out.push(ClipEntry {
            spec,
            scene: SceneKind::Knob(s),
        });
    }
    for (spec, s) in scenes_wfc::clips() {
        out.push(ClipEntry {
            spec,
            scene: SceneKind::Wfc(s),
        });
    }
    for (spec, s) in scenes_experiment::clips() {
        out.push(ClipEntry {
            spec,
            scene: SceneKind::Exp(s),
        });
    }
    for (spec, s) in scenes_hud::clips() {
        out.push(ClipEntry {
            spec,
            scene: SceneKind::Hud(s),
        });
    }
    out
}

fn main() -> Result<()> {
    let args = Args::parse();
    let entries: Vec<ClipEntry> = all_clips()
        .into_iter()
        .filter(|e| match &args.only {
            Some(flt) => {
                let path_id = format!("{}/{}", e.spec.chapter, e.spec.filename);
                path_id.contains(flt) || e.spec.id.contains(flt)
            }
            None => true,
        })
        .collect();

    if args.list {
        for e in &entries {
            println!(
                "{:<24} {:<38} {}x{} @ {}fps  {:.1}s  [{}]",
                e.spec.chapter,
                e.spec.filename,
                e.spec.width,
                e.spec.height,
                e.spec.fps,
                e.spec.duration_secs,
                e.spec.detail_level
            );
        }
        println!("Total: {} clips", entries.len());
        return Ok(());
    }

    if entries.is_empty() {
        anyhow::bail!("no clips matched filter {:?}", args.only);
    }

    let t0 = Instant::now();
    println!(
        "Loading fonts and precomputing assets for {} clips...",
        entries.len()
    );
    let fonts = Arc::new(FontSet::load()?);

    let need_solver = entries
        .iter()
        .any(|e| matches!(e.scene, SceneKind::Solver(_)));
    let need_knobs = entries
        .iter()
        .any(|e| matches!(e.scene, SceneKind::Knob(_)));
    let need_wfc = entries.iter().any(|e| matches!(e.scene, SceneKind::Wfc(_)));
    let need_exp = entries.iter().any(|e| matches!(e.scene, SceneKind::Exp(_)));

    let solver_assets = need_solver.then(|| Arc::new(SolverAssets::build()));
    let knob_assets = need_knobs.then(|| Arc::new(KnobAssets::build()));
    let wfc_assets = need_wfc.then(|| Arc::new(WfcAssets::build()));
    let exp_data = if need_exp {
        Some(Arc::new(ExperimentData::load(&args.results_json)?))
    } else {
        None
    };

    println!(
        "Assets ready in {:.2}s. Encoding with {} job(s)...",
        t0.elapsed().as_secs_f32(),
        args.jobs.max(1)
    );

    fs::create_dir_all(&args.out_dir)?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(args.jobs.max(1))
        .build()?;

    let verify = !args.no_verify;
    let out_dir = args.out_dir.clone();
    let total = entries.len();
    let done_counter = Arc::new(Mutex::new(0usize));
    let records: Arc<Mutex<Vec<ClipRecord>>> = Arc::new(Mutex::new(Vec::with_capacity(total)));
    let first_err: Arc<Mutex<Option<anyhow::Error>>> = Arc::new(Mutex::new(None));

    pool.scope(|scope| {
        for entry in &entries {
            let fonts = Arc::clone(&fonts);
            let solver_assets = solver_assets.clone();
            let knob_assets = knob_assets.clone();
            let wfc_assets = wfc_assets.clone();
            let exp_data = exp_data.clone();
            let out_dir = out_dir.clone();
            let done_counter = Arc::clone(&done_counter);
            let records = Arc::clone(&records);
            let first_err = Arc::clone(&first_err);

            scope.spawn(move |_| {
                if first_err.lock().unwrap().is_some() {
                    return;
                }
                let res = encode_clip_webm(
                    &entry.spec,
                    &out_dir,
                    verify,
                    &|pm: &mut Pixmap, t: f32, _fi: usize| match &entry.scene {
                        SceneKind::Rule(s) => scenes_rules::render(s, pm, &fonts, t),
                        SceneKind::Solver(s) => {
                            scenes_solver::render(s, pm, &fonts, solver_assets.as_ref().unwrap(), t)
                        }
                        SceneKind::Knob(s) => {
                            scenes_knobs::render(s, pm, &fonts, knob_assets.as_ref().unwrap(), t)
                        }
                        SceneKind::Wfc(s) => {
                            scenes_wfc::render(s, pm, &fonts, wfc_assets.as_ref().unwrap(), t)
                        }
                        SceneKind::Exp(s) => {
                            scenes_experiment::render(s, pm, &fonts, exp_data.as_ref().unwrap(), t)
                        }
                        SceneKind::Hud(s) => scenes_hud::render(s, pm, &fonts, t),
                    },
                );
                match res {
                    Ok(rec) => {
                        let mut dc = done_counter.lock().unwrap();
                        *dc += 1;
                        println!(
                            "[{:>2}/{:>2}] {}/{} ({}x{}@{}fps, {:.1}s, {:.2} MB, alpha={}, {:.1}s)",
                            *dc,
                            total,
                            rec.chapter,
                            entry.spec.filename,
                            rec.width,
                            rec.height,
                            rec.fps,
                            rec.duration_secs,
                            rec.file_bytes as f64 / (1024.0 * 1024.0),
                            rec.alpha_mode,
                            rec.elapsed_secs
                        );
                        records.lock().unwrap().push(rec);
                    }
                    Err(e) => {
                        let mut slot = first_err.lock().unwrap();
                        if slot.is_none() {
                            *slot = Some(e);
                        }
                    }
                }
            });
        }
    });

    if let Some(err) = first_err.lock().unwrap().take() {
        return Err(err);
    }

    let mut recs = Arc::try_unwrap(records).unwrap().into_inner().unwrap();
    let json_path = args.out_dir.join("catalog.json");
    if args.only.is_some()
        && let Ok(existing_raw) = fs::read_to_string(&json_path)
        && let Ok(existing) = serde_json::from_str::<Vec<ClipRecord>>(&existing_raw)
    {
        let mut merged: std::collections::BTreeMap<String, ClipRecord> =
            existing.into_iter().map(|r| (r.id.clone(), r)).collect();
        for r in recs {
            merged.insert(r.id.clone(), r);
        }
        recs = merged.into_values().collect();
    }
    recs.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));

    fs::write(&json_path, serde_json::to_string_pretty(&recs)?)?;

    let md_path = args.out_dir.join("CATALOG.md");
    fs::write(&md_path, build_catalog_md(&recs))?;

    let total_mb: f64 = recs.iter().map(|r| r.file_bytes as f64).sum::<f64>() / (1024.0 * 1024.0);
    println!(
        "Done! Rendered {} clips ({:.2} MB total) in {:.1}s -> {}",
        recs.len(),
        total_mb,
        t0.elapsed().as_secs_f32(),
        args.out_dir.display()
    );
    Ok(())
}

fn build_catalog_md(recs: &[ClipRecord]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Video Assets Catalog\n");
    let _ = writeln!(
        out,
        "Transparent VP9 (`yuva420p`, `alpha_mode=1`) animation clips ready for Kdenlive.\n"
    );
    let _ = writeln!(
        out,
        "| File | Title | Res | FPS | Dur | Size | Detail | Script Beat |"
    );
    let _ = writeln!(out, "|---|---|---:|---:|---:|---:|---|---|");
    for r in recs {
        let mb = r.file_bytes as f64 / (1024.0 * 1024.0);
        let _ = writeln!(
            out,
            "| `{}` | {} | {}x{} | {} | {:.1}s | {:.2} MB | {} | {} |",
            r.relative_path,
            r.title,
            r.width,
            r.height,
            r.fps,
            r.duration_secs,
            mb,
            r.detail_level,
            r.script_beat
        );
    }
    out
}
