//! Controlled swap-threshold strategy experiment for Qwirkle.
//!
//! Uses Common Random Numbers (CRN) and paired seat rotation across all seats
//! to eliminate seed luck and first-mover bias.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::Result;
use clap::Parser;
use qwirkle_core::{
    GenerationEvent, QwirkleSim, SimConfig, TieBreak, TurnAction, ensure_parent_dir,
};
use qwirkle_render::{ChartSeries, Theme, write_line_chart_svg};
use rayon::prelude::*;
use serde::Serialize;

#[derive(Parser, Debug)]
#[command(
    name = "swap_experiment",
    about = "Empirical study of optimal swap_threshold strategies in Qwirkle"
)]
struct Args {
    /// Number of base seeds per configuration (each seed rotates focal player across all seats).
    #[arg(long, default_value_t = 200)]
    seeds: usize,
    /// Maximum swap threshold `T` tested (sweeps `0..=max_threshold`).
    #[arg(long, default_value_t = 10)]
    max_threshold: u32,
    /// Standard bag size for Experiments A & B (Experiment C tests `stones` and `stones * 2`).
    #[arg(long, default_value_t = 108)]
    stones: usize,
    /// Directory receiving `results.json`, `summary.csv`, and SVG charts.
    #[arg(long, default_value = "docs/experiments/swap_threshold")]
    out_dir: PathBuf,
}

#[derive(Clone, Debug, Serialize)]
struct CompetitiveRow {
    players: usize,
    tie_break: &'static str,
    threshold: u32,
    games: usize,
    win_rate: f64,
    mean_margin: f64,
    margin_ci95: f64,
    mean_focal_score: f64,
    mean_opp_score: f64,
    mean_focal_swaps: f64,
    mean_focal_qwirkles: f64,
    stall_rate: f64,
}

#[derive(Clone, Debug, Serialize)]
struct HeadToHeadCell {
    t_a: u32,
    t_b: u32,
    win_rate_a: f64,
    mean_margin_a: f64,
}

#[derive(Clone, Debug, Serialize)]
struct RoundRobinResult {
    seeds: usize,
    thresholds: Vec<u32>,
    matrix: Vec<HeadToHeadCell>,
    avg_win_rate: Vec<(u32, f64)>,
    condorcet_winner: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
struct SelfPlayRow {
    stones: usize,
    threshold: u32,
    games: usize,
    mean_table_score: f64,
    mean_tiles_placed: f64,
    mean_qwirkles: f64,
    mean_compactness: f64,
    mean_turns: f64,
    early_stall_rate: f64,
}

#[derive(Clone, Debug, Serialize)]
struct ExperimentReport {
    seeds: usize,
    stones: usize,
    max_threshold: u32,
    elapsed_secs: f64,
    competitive: Vec<CompetitiveRow>,
    round_robin_2p: RoundRobinResult,
    self_play_4p: Vec<SelfPlayRow>,
}

struct GameOutcome {
    scores: Vec<u32>,
    swaps: Vec<usize>,
    qwirkles: Vec<usize>,
    tiles_placed: usize,
    turns: usize,
    compactness: f64,
}

fn play_game(
    players: usize,
    seed: u64,
    stones: usize,
    thresholds: Vec<u32>,
    tie_break: TieBreak,
) -> GameOutcome {
    let mut sim = QwirkleSim::new(SimConfig {
        players,
        seed,
        total_stones: stones,
        swap_threshold: 0,
        player_swap_thresholds: thresholds,
        tie_break,
        ..SimConfig::default()
    });
    let mut swaps = vec![0usize; players];
    let mut qwirkles = vec![0usize; players];
    while let Some(ev) = sim.step() {
        if let GenerationEvent::QwirkleTurn {
            player_id,
            action,
            qwirkles_scored,
            ..
        } = ev
        {
            if matches!(action, TurnAction::Swap { .. }) {
                swaps[player_id] += 1;
            }
            qwirkles[player_id] += qwirkles_scored as usize;
        }
    }
    let metrics = sim.board().structural_metrics();
    GameOutcome {
        scores: sim.scores().to_vec(),
        swaps,
        qwirkles,
        tiles_placed: sim.history().len(),
        turns: sim.turn_index(),
        compactness: metrics.compactness,
    }
}

fn mean_and_ci95(values: &[f64]) -> (f64, f64) {
    let n = values.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let mean = values.iter().sum::<f64>() / n as f64;
    if n < 2 {
        return (mean, 0.0);
    }
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1) as f64;
    let se = (var / n as f64).sqrt();
    (mean, 1.96 * se)
}

fn win_share(scores: &[u32], seat: usize) -> f64 {
    let max_score = *scores.iter().max().unwrap_or(&0);
    if scores[seat] != max_score {
        return 0.0;
    }
    let winners = scores.iter().filter(|&&s| s == max_score).count();
    1.0 / winners as f64
}

fn run_competitive(
    players: usize,
    tie_break: TieBreak,
    tb_label: &'static str,
    seeds: usize,
    stones: usize,
    max_threshold: u32,
) -> Vec<CompetitiveRow> {
    (0..=max_threshold)
        .map(|threshold| {
            let outcomes: Vec<(f64, f64, f64, f64, f64, f64, f64)> = (0..seeds)
                .into_par_iter()
                .flat_map_iter(|s| {
                    let seed = 10_000u64 + s as u64;
                    (0..players).map(move |seat| {
                        let mut ts = vec![0u32; players];
                        ts[seat] = threshold;
                        let out = play_game(players, seed, stones, ts, tie_break);
                        let focal = out.scores[seat] as f64;
                        let opp_avg = out
                            .scores
                            .iter()
                            .enumerate()
                            .filter(|&(i, _)| i != seat)
                            .map(|(_, &sc)| sc as f64)
                            .sum::<f64>()
                            / (players - 1) as f64;
                        let win = win_share(&out.scores, seat);
                        let stalled = if out.tiles_placed < stones { 1.0 } else { 0.0 };
                        (
                            win,
                            focal - opp_avg,
                            focal,
                            opp_avg,
                            out.swaps[seat] as f64,
                            out.qwirkles[seat] as f64,
                            stalled,
                        )
                    })
                })
                .collect();

            let games = outcomes.len();
            let margins: Vec<f64> = outcomes.iter().map(|x| x.1).collect();
            let (mean_margin, margin_ci95) = mean_and_ci95(&margins);
            let denom = games as f64;
            CompetitiveRow {
                players,
                tie_break: tb_label,
                threshold,
                games,
                win_rate: outcomes.iter().map(|x| x.0).sum::<f64>() / denom,
                mean_margin,
                margin_ci95,
                mean_focal_score: outcomes.iter().map(|x| x.2).sum::<f64>() / denom,
                mean_opp_score: outcomes.iter().map(|x| x.3).sum::<f64>() / denom,
                mean_focal_swaps: outcomes.iter().map(|x| x.4).sum::<f64>() / denom,
                mean_focal_qwirkles: outcomes.iter().map(|x| x.5).sum::<f64>() / denom,
                stall_rate: outcomes.iter().map(|x| x.6).sum::<f64>() / denom,
            }
        })
        .collect()
}

fn run_round_robin_2p(seeds: usize, stones: usize, max_rr: u32) -> RoundRobinResult {
    let thresholds: Vec<u32> = (0..=max_rr).collect();
    let mut matrix = Vec::new();
    let mut avg_wins = vec![0.0f64; thresholds.len()];

    for (ia, &t_a) in thresholds.iter().enumerate() {
        for (ib, &t_b) in thresholds.iter().enumerate() {
            if ia == ib {
                matrix.push(HeadToHeadCell {
                    t_a,
                    t_b,
                    win_rate_a: 0.5,
                    mean_margin_a: 0.0,
                });
                continue;
            }
            if ia > ib {
                continue;
            }
            let pairs: Vec<(f64, f64)> = (0..seeds)
                .into_par_iter()
                .flat_map_iter(|s| {
                    let seed = 50_000u64 + s as u64;
                    [(t_a, t_b, 0usize), (t_b, t_a, 1usize)].into_iter().map(
                        move |(p0, p1, seat_a)| {
                            let out =
                                play_game(2, seed, stones, vec![p0, p1], TieBreak::Lexicographic);
                            let win_a = win_share(&out.scores, seat_a);
                            let margin_a =
                                out.scores[seat_a] as f64 - out.scores[1 - seat_a] as f64;
                            (win_a, margin_a)
                        },
                    )
                })
                .collect();
            let denom = pairs.len() as f64;
            let wr_a = pairs.iter().map(|x| x.0).sum::<f64>() / denom;
            let margin_a = pairs.iter().map(|x| x.1).sum::<f64>() / denom;
            matrix.push(HeadToHeadCell {
                t_a,
                t_b,
                win_rate_a: wr_a,
                mean_margin_a: margin_a,
            });
            matrix.push(HeadToHeadCell {
                t_a: t_b,
                t_b: t_a,
                win_rate_a: 1.0 - wr_a,
                mean_margin_a: -margin_a,
            });
            avg_wins[ia] += wr_a;
            avg_wins[ib] += 1.0 - wr_a;
        }
    }

    let opp_count = (thresholds.len() - 1).max(1) as f64;
    let avg_win_rate: Vec<(u32, f64)> = thresholds
        .iter()
        .enumerate()
        .map(|(i, &t)| (t, avg_wins[i] / opp_count))
        .collect();

    let condorcet_winner = thresholds.iter().copied().find(|&t_a| {
        thresholds.iter().filter(|&&t_b| t_b != t_a).all(|&t_b| {
            matrix
                .iter()
                .find(|c| c.t_a == t_a && c.t_b == t_b)
                .is_some_and(|c| c.win_rate_a > 0.5)
        })
    });

    matrix.sort_by_key(|c| (c.t_a, c.t_b));
    RoundRobinResult {
        seeds,
        thresholds,
        matrix,
        avg_win_rate,
        condorcet_winner,
    }
}

fn run_self_play_4p(seeds: usize, stones_list: &[usize], max_threshold: u32) -> Vec<SelfPlayRow> {
    let mut rows = Vec::new();
    for &stones in stones_list {
        for threshold in 0..=max_threshold {
            let outs: Vec<GameOutcome> = (0..seeds)
                .into_par_iter()
                .map(|s| {
                    let seed = 90_000u64 + s as u64;
                    play_game(4, seed, stones, vec![threshold; 4], TieBreak::Lexicographic)
                })
                .collect();
            let n = outs.len() as f64;
            rows.push(SelfPlayRow {
                stones,
                threshold,
                games: outs.len(),
                mean_table_score: outs
                    .iter()
                    .map(|o| o.scores.iter().sum::<u32>() as f64)
                    .sum::<f64>()
                    / n,
                mean_tiles_placed: outs.iter().map(|o| o.tiles_placed as f64).sum::<f64>() / n,
                mean_qwirkles: outs
                    .iter()
                    .map(|o| o.qwirkles.iter().sum::<usize>() as f64)
                    .sum::<f64>()
                    / n,
                mean_compactness: outs.iter().map(|o| o.compactness).sum::<f64>() / n,
                mean_turns: outs.iter().map(|o| o.turns as f64).sum::<f64>() / n,
                early_stall_rate: outs
                    .iter()
                    .filter(|o| o.tiles_placed < (stones * 9 / 10))
                    .count() as f64
                    / n,
            });
        }
    }
    rows
}

fn main() -> Result<()> {
    let args = Args::parse();
    let start = Instant::now();
    let rr_seeds = (args.seeds / 2).max(20);
    let sp_seeds = (args.seeds / 2).max(20);
    let max_rr = args.max_threshold.min(8);

    eprintln!(
        "running swap_experiment: seeds={}, rr_seeds={}, sp_seeds={}, stones={}, max_T={}",
        args.seeds, rr_seeds, sp_seeds, args.stones, args.max_threshold
    );

    let mut competitive = Vec::new();
    for (players, tb, label) in [
        (2, TieBreak::Lexicographic, "lexicographic"),
        (2, TieBreak::AvoidFiveLine, "avoid_five_line"),
        (4, TieBreak::Lexicographic, "lexicographic"),
        (4, TieBreak::AvoidFiveLine, "avoid_five_line"),
    ] {
        competitive.extend(run_competitive(
            players,
            tb,
            label,
            args.seeds,
            args.stones,
            args.max_threshold,
        ));
    }

    let round_robin_2p = run_round_robin_2p(rr_seeds, args.stones, max_rr);
    let self_play_4p = run_self_play_4p(
        sp_seeds,
        &[args.stones, args.stones * 2],
        args.max_threshold,
    );
    let elapsed_secs = start.elapsed().as_secs_f64();

    let report = ExperimentReport {
        seeds: args.seeds,
        stones: args.stones,
        max_threshold: args.max_threshold,
        elapsed_secs,
        competitive,
        round_robin_2p,
        self_play_4p,
    };

    fs::create_dir_all(&args.out_dir)?;
    let json_path = args.out_dir.join("results.json");
    ensure_parent_dir(&json_path)?;
    fs::write(&json_path, serde_json::to_vec_pretty(&report)?)?;

    // Write CSV for Experiment A.
    let mut csv = String::from(
        "players,tie_break,threshold,games,win_rate,mean_margin,margin_ci95,mean_focal_score,mean_opp_score,mean_focal_swaps,mean_focal_qwirkles,stall_rate\n",
    );
    for r in &report.competitive {
        csv.push_str(&format!(
            "{},{},{},{},{:.5},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.4}\n",
            r.players,
            r.tie_break,
            r.threshold,
            r.games,
            r.win_rate,
            r.mean_margin,
            r.margin_ci95,
            r.mean_focal_score,
            r.mean_opp_score,
            r.mean_focal_swaps,
            r.mean_focal_qwirkles,
            r.stall_rate
        ));
    }
    fs::write(args.out_dir.join("summary.csv"), csv)?;

    // Build SVG charts for win rate and score margin vs threshold.
    let series_defs = [
        (2, "lexicographic", "2P Lex"),
        (2, "avoid_five_line", "2P Avoid-5"),
        (4, "lexicographic", "4P Lex"),
        (4, "avoid_five_line", "4P Avoid-5"),
    ];
    let wr_series: Vec<ChartSeries> = series_defs
        .iter()
        .map(|&(p, tb, label)| ChartSeries {
            label: label.to_string(),
            points: report
                .competitive
                .iter()
                .filter(|r| r.players == p && r.tie_break == tb)
                .map(|r| (r.threshold as f64, r.win_rate * 100.0))
                .collect(),
        })
        .collect();
    write_line_chart_svg(
        &args.out_dir.join("chart_winrate.svg"),
        "Win Rate vs Swap Threshold (vs Greedy T=0)",
        "Swap Threshold T",
        "Win Rate (%)",
        &wr_series,
        Theme::Dark,
        1200,
        620,
    )?;

    let margin_series: Vec<ChartSeries> = series_defs
        .iter()
        .map(|&(p, tb, label)| ChartSeries {
            label: label.to_string(),
            points: report
                .competitive
                .iter()
                .filter(|r| r.players == p && r.tie_break == tb)
                .map(|r| (r.threshold as f64, r.mean_margin))
                .collect(),
        })
        .collect();
    write_line_chart_svg(
        &args.out_dir.join("chart_margin.svg"),
        "Mean Score Margin vs Swap Threshold (vs Greedy T=0)",
        "Swap Threshold T",
        "Score Margin (Focal - Opp Avg)",
        &margin_series,
        Theme::Dark,
        1200,
        620,
    )?;

    // Print concise markdown summary.
    println!(
        "completed in {:.2}s -> {}",
        elapsed_secs,
        args.out_dir.display()
    );
    println!("\n### Experiment A: Competitive vs Greedy (T=0)");
    println!("| P | Tie-Break | T | Win% | Margin ±95%CI | Swaps | Qwirkles | Stall% |");
    println!("|---:|---|---:|---:|---:|---:|---:|---:|");
    for r in &report.competitive {
        println!(
            "| {} | {} | {} | {:.1}% | {:+.2} ±{:.2} | {:.2} | {:.2} | {:.1}% |",
            r.players,
            r.tie_break,
            r.threshold,
            r.win_rate * 100.0,
            r.mean_margin,
            r.margin_ci95,
            r.mean_focal_swaps,
            r.mean_focal_qwirkles,
            r.stall_rate * 100.0
        );
    }

    println!(
        "\n### Experiment B: 2P Round-Robin Avg Win Rate (condorcet_winner={:?})",
        report.round_robin_2p.condorcet_winner
    );
    for &(t, wr) in &report.round_robin_2p.avg_win_rate {
        println!("- T={t}: {:.1}%", wr * 100.0);
    }

    println!("\n### Experiment C: 4P Symmetric Self-Play");
    println!("| Stones | T | Table Score | Tiles | Qwirkles | Compact | Turns | EarlyStall% |");
    println!("|---:|---:|---:|---:|---:|---:|---:|---:|");
    for r in &report.self_play_4p {
        println!(
            "| {} | {} | {:.1} | {:.1} | {:.2} | {:.3} | {:.1} | {:.1}% |",
            r.stones,
            r.threshold,
            r.mean_table_score,
            r.mean_tiles_placed,
            r.mean_qwirkles,
            r.mean_compactness,
            r.mean_turns,
            r.early_stall_rate * 100.0
        );
    }

    Ok(())
}
