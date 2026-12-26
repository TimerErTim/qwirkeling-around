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

    let html_path = args.out_dir.join("preview.html");
    fs::write(&html_path, build_preview_html(&recs))?;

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

fn build_preview_html(recs: &[ClipRecord]) -> String {
    let mut out = String::from(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>qwirkeling-around — Transparent WebM Preview</title>
<style>
  :root { --bg: repeating-conic-gradient(#4e4238 0% 25%, #362e27 0% 50%) 0 0 / 28px 28px; }
  body { margin: 0; font-family: ui-monospace, monospace; background: #141312; color: #f4efe2; }
  header { position: sticky; top: 0; z-index: 10; display: flex; flex-wrap: wrap; gap: 10px; align-items: center; padding: 12px 18px; background: #201e1b; border-bottom: 3px solid #090807; }
  button { font: 800 12px ui-monospace, monospace; padding: 6px 12px; border: 2px solid #090807; background: #ffd43b; color: #090807; cursor: pointer; }
  button.alt { background: #2a2621; color: #f4efe2; }
  main { display: grid; grid-template-columns: repeat(auto-fill, minmax(420px, 1fr)); gap: 16px; padding: 18px; }
  .card { border: 3px solid #090807; background: #201e1b; box-shadow: 4px 4px 0 #050504; overflow: hidden; }
  .stage { background: var(--bg); display: flex; align-items: center; justify-content: center; min-height: 220px; padding: 10px; }
  video { max-width: 100%; max-height: 320px; display: block; }
  .meta { padding: 8px 12px; font-size: 12px; border-top: 2px solid #090807; }
  .meta b { color: #ffd43b; }
</style>
</head>
<body>
<header>
  <strong>TRANSPARENT WEBM ALPHA GALLERY (41 CLIPS)</strong>
  <button onclick="setBg('repeating-conic-gradient(#4e4238 0% 25%, #362e27 0% 50%) 0 0 / 28px 28px')">CHECKER</button>
  <button class="alt" onclick="setBg('linear-gradient(135deg, #5e3a24, #2d1b12)')">TAVERN WOOD</button>
  <button class="alt" onclick="setBg('#f4efe2')">BRIGHT PAPER</button>
  <button class="alt" onclick="setBg('#00ff88')">CHROMA GREEN</button>
  <button class="alt" onclick="setBg('#000000')">BLACK</button>
</header>
<main>
"#,
    );
    for r in recs {
        let _ = writeln!(
            out,
            r#"<div class="card"><div class="stage"><video src="{}" autoplay loop muted playsinline></video></div><div class="meta"><b>{}</b> — {}x{} @ {}fps · {}</div></div>"#,
            r.relative_path, r.relative_path, r.width, r.height, r.fps, r.title
        );
    }
    out.push_str(
        r#"</main>
<script>function setBg(v){document.documentElement.style.setProperty('--bg',v);}</script>
</body>
</html>
"#,
    );
    out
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

#[cfg(test)]
mod tests {
    use super::*;
    use qwirkle_core::{Board, Coord, TileMask, allowed_tiles_for_line};

    #[test]
    fn greedy_eval_fixture_matches_verified_scores() {
        let fx = scenes_solver::greedy_eval_fixture();
        let mut b = Board::new();
        for (c, t) in fx.board_tiles {
            b.apply_move(&[(c, t)]).unwrap();
        }
        assert!(b.validate_full_state().is_ok());
        let scores: Vec<u32> = fx.candidates.iter().map(|c| c.2).collect();
        assert_eq!(scores, vec![2, 3, 4, 12]);
    }

    #[test]
    fn tiebreak_fixture_scores_equal_five_with_different_five_line_counts() {
        let fx = scenes_knobs::tiebreak_fixture();
        let mut b = Board::new();
        for (c, t) in fx.base {
            b.apply_move(&[(c, t)]).unwrap();
        }
        assert!(b.validate_full_state().is_ok());
        let ls = b.validate_and_score_move(&[fx.left_move]).unwrap();
        let rs = b.validate_and_score_move(&[fx.right_move]).unwrap();
        assert_eq!(ls.points, 5);
        assert_eq!(rs.points, 5);
        assert_eq!(ls.five_lines_created, 1);
        assert_eq!(rs.five_lines_created, 0);
    }

    #[test]
    fn compactness_fixtures_are_legal_and_exact() {
        let (compact, dendrite) = scenes_knobs::compactness_fixtures();
        let mut bc = Board::new();
        for (c, t) in compact {
            bc.apply_move(&[(c, t)]).unwrap();
        }
        assert!(bc.validate_full_state().is_ok());
        let mc = bc.structural_metrics();
        assert_eq!((mc.tile_count, mc.perimeter), (12, 14));

        let mut bd = Board::new();
        for (c, t) in dendrite {
            bd.apply_move(&[(c, t)]).unwrap();
        }
        assert!(bd.validate_full_state().is_ok());
        let md = bd.structural_metrics();
        assert_eq!((md.tile_count, md.perimeter), (12, 26));
    }

    #[test]
    fn wfc_walkthrough_and_entropy_fixtures_are_real_and_sound() {
        let wt = scenes_wfc::build_propagate_walkthrough();
        assert_eq!(wt.stages.len(), 7);
        // Stage 1: 4 orthogonal neighbors narrowed to 10 legal tiles.
        let s1 = &wt.stages[1].0;
        for c in [
            Coord::new(2, 1),
            Coord::new(4, 1),
            Coord::new(3, 0),
            Coord::new(3, 2),
        ] {
            assert_eq!(s1.get(c).count_tiles(), 10);
        }
        // Stage 2: axis locked -> (2,1) and (5,1) have 4 Red tiles; (1,1) & (6,1) stay 36.
        let s2 = &wt.stages[2].0;
        assert_eq!(s2.get(Coord::new(2, 1)).count_tiles(), 4);
        assert_eq!(s2.get(Coord::new(5, 1)).count_tiles(), 4);
        assert_eq!(s2.get(Coord::new(1, 1)).count_tiles(), 36);
        assert_eq!(s2.get(Coord::new(6, 1)).count_tiles(), 36);
        // Stage 6: length 6 automatically seals (0,1) and (7,1) to EMPTY_BIT.
        let s6 = &wt.stages[6].0;
        assert_eq!(s6.get(Coord::new(0, 1)), TileMask(TileMask::EMPTY_BIT));
        assert_eq!(s6.get(Coord::new(7, 1)), TileMask(TileMask::EMPTY_BIT));

        let (before, after, target) = scenes_wfc::build_entropy_fixture();
        assert_eq!(before.get(target).count_tiles(), 2);
        assert!(after.get(target).single_tile().is_some());
    }

    #[test]
    fn swap_and_hud_fixtures_are_consistent() {
        let (_hand, swap_indices, replacement) = scenes_experiment::swap_synergy_fixture();
        assert_eq!(swap_indices, vec![2, 3, 4, 5]);
        assert_eq!(replacement.len(), swap_indices.len());

        let q_line = scenes_hud::stinger_qwirkle_tiles();
        assert!(allowed_tiles_for_line(&q_line).is_some());

        let mut bo = Board::new();
        for (c, t) in scenes_hud::outro_cluster_tiles() {
            bo.apply_move(&[(c, t)]).unwrap();
        }
        assert!(bo.validate_full_state().is_ok());
    }
}
