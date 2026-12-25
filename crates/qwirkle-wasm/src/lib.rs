//! WebAssembly bindings exposing live Qwirkle solver & WFC generators,
//! keyframed timeline scrubbing, SVG export, and Motion-Canvas v2 trace export.

use std::collections::HashMap;

use qwirkle_core::{
    BoardSnapshot, Bounds, CellDomainView, Coord, GenerationEvent, HighlightKind, Observer,
    PlacedTile, QwirkleSim, RecordingObserver, RunStatus, SimConfig, SnapshotPolicy, StepMetrics,
    TieBreak, TileMask, WfcOutcome,
};
use qwirkle_render::{RenderColorMode, RenderOptions, Theme, render_svg};
use qwirkle_wfc::{AffinityGuide, UniformGuide, WfcConfig, WfcGenerator, WfcSelectionMode};
use serde::Serialize;
use serde_json::json;
use wasm_bindgen::prelude::*;

const WFC_KEYFRAME_STRIDE: usize = 32;

enum EngineKind {
    Sim(Box<QwirkleSim>),
    WfcUniform(Box<WfcGenerator<UniformGuide>>),
    WfcAffinity(Box<WfcGenerator<AffinityGuide>>),
}

struct WfcKeyframe {
    cells: Vec<TileMask>,
    placed: Vec<PlacedTile>,
}

struct WfcStepMeta {
    highlighted: Vec<Coord>,
    highlight_kind: HighlightKind,
    propagated: Vec<Coord>,
    completed_qwirkles: Vec<Vec<Coord>>,
    metrics: StepMetrics,
}

enum HistoryStore {
    Sim(Vec<BoardSnapshot>),
    Wfc {
        bounds: Bounds,
        width: usize,
        height: usize,
        keyframes: Vec<WfcKeyframe>,
        steps: Vec<WfcStepMeta>,
    },
}

impl HistoryStore {
    fn len(&self) -> usize {
        match self {
            HistoryStore::Sim(snaps) => snaps.len(),
            HistoryStore::Wfc { steps, .. } => steps.len(),
        }
    }
}

#[derive(Clone, Serialize)]
struct MetricPoint {
    step: usize,
    tiles: usize,
    qwirkles: usize,
    compactness: f64,
    anchors: usize,
    entropy: f64,
}

fn sanitize_non_neg_finite(val: f64, fallback: f64) -> f64 {
    if val.is_finite() && val >= 0.0 {
        val
    } else {
        fallback
    }
}

fn render_svg_with_opts(
    snap: &BoardSnapshot,
    color_mode: &str,
    theme: &str,
    show_anchors: bool,
    show_wfc_domains: bool,
    show_highlights: bool,
) -> String {
    let cm = match color_mode {
        "age-heatmap" | "age_heatmap" => RenderColorMode::AgeHeatmap,
        "player-territory" | "player_territory" => RenderColorMode::PlayerTerritory,
        "organic-biome" | "organic_biome" => RenderColorMode::OrganicBiome,
        _ => RenderColorMode::Qwirkle,
    };
    let th = if theme == "light" {
        Theme::Light
    } else {
        Theme::Dark
    };
    let opts = RenderOptions {
        cell_size: 48,
        color_mode: cm,
        theme: th,
        show_anchors,
        show_wfc_domains,
        show_highlights,
        ..RenderOptions::default()
    };
    render_svg(snap, &opts)
}

/// Renders an arbitrary JSON-serialized [`BoardSnapshot`] to SVG (used in TRACE mode).
#[wasm_bindgen]
pub fn render_snapshot_svg(
    snapshot_json: &str,
    color_mode: &str,
    theme: &str,
    show_anchors: bool,
    show_wfc_domains: bool,
    show_highlights: bool,
) -> Result<String, JsValue> {
    let snap: BoardSnapshot = serde_json::from_str(snapshot_json)
        .map_err(|e| JsValue::from_str(&format!("invalid snapshot JSON: {e}")))?;
    Ok(render_svg_with_opts(
        &snap,
        color_mode,
        theme,
        show_anchors,
        show_wfc_domains,
        show_highlights,
    ))
}

#[wasm_bindgen]
pub struct WasmEngine {
    kind: EngineKind,
    recorder: RecordingObserver,
    history: HistoryStore,
    events: Vec<GenerationEvent>,
    metrics: Vec<MetricPoint>,
    finished: bool,
}

#[wasm_bindgen]
impl WasmEngine {
    /// Creates a live deterministic Qwirkle solver simulation.
    pub fn new_sim(
        players: usize,
        seed: u64,
        total_stones: usize,
        swap_threshold: u32,
        avoid_five: bool,
    ) -> Self {
        let cfg = SimConfig {
            players: players.clamp(1, 16),
            seed,
            total_stones: total_stones.clamp(1, 5000),
            swap_threshold,
            tie_break: if avoid_five {
                TieBreak::AvoidFiveLine
            } else {
                TieBreak::Lexicographic
            },
            ..SimConfig::default()
        };
        let sim = QwirkleSim::new(cfg.clone());
        let mut recorder = RecordingObserver::new(SnapshotPolicy::Never);
        let start = GenerationEvent::RunStarted {
            generator: "qwirkle_sim".to_string(),
            seed: cfg.seed,
            metadata: json!({
                "players": cfg.players,
                "total_stones": cfg.total_stones,
                "swap_threshold": cfg.swap_threshold,
                "tie_break": cfg.tie_break,
            }),
        };
        recorder.on_event(&start, None);
        let snap = sim.snapshot();
        Self {
            kind: EngineKind::Sim(Box::new(sim)),
            recorder,
            history: HistoryStore::Sim(vec![snap]),
            events: vec![start],
            metrics: vec![MetricPoint {
                step: 0,
                tiles: 0,
                qwirkles: 0,
                compactness: 0.0,
                anchors: 0,
                entropy: 0.0,
            }],
            finished: false,
        }
    }

    /// Creates a live WFC generator (`uniform` or `affinity` guide) with keyframed history.
    #[allow(clippy::too_many_arguments)]
    pub fn new_wfc(
        width: usize,
        height: usize,
        seed: u64,
        empty_weight: f64,
        frontier: bool,
        affinity: bool,
        line_bonus: f64,
        stop_when_frontier_empty: bool,
    ) -> Self {
        let cfg = WfcConfig {
            width: width.clamp(4, 64),
            height: height.clamp(4, 64),
            seed,
            empty_weight: sanitize_non_neg_finite(empty_weight, 2.5),
            selection_mode: if frontier {
                WfcSelectionMode::FrontierMinEntropy
            } else {
                WfcSelectionMode::GlobalMinEntropy
            },
            stop_when_frontier_empty,
            ..WfcConfig::default()
        };
        let safe_bonus = sanitize_non_neg_finite(line_bonus, 2.5);
        let (kind, bounds, w, h, init_cells) = if affinity {
            let g = WfcGenerator::affinity(cfg.clone(), safe_bonus);
            let b = g.grid().bounds();
            let w = g.grid().width();
            let h = g.grid().height();
            let cells = g.grid().cells().to_vec();
            (EngineKind::WfcAffinity(Box::new(g)), b, w, h, cells)
        } else {
            let g = WfcGenerator::uniform(cfg.clone());
            let b = g.grid().bounds();
            let w = g.grid().width();
            let h = g.grid().height();
            let cells = g.grid().cells().to_vec();
            (EngineKind::WfcUniform(Box::new(g)), b, w, h, cells)
        };
        let mut recorder = RecordingObserver::new(SnapshotPolicy::Never);
        let start = GenerationEvent::RunStarted {
            generator: "qwirkle_wfc".to_string(),
            seed: cfg.seed,
            metadata: json!({
                "width": cfg.width,
                "height": cfg.height,
                "empty_weight": cfg.empty_weight,
                "selection_mode": cfg.selection_mode,
                "guide": if affinity { "affinity" } else { "uniform" },
                "line_bonus": safe_bonus,
                "stop_when_frontier_empty": cfg.stop_when_frontier_empty,
            }),
        };
        recorder.on_event(&start, None);
        Self {
            kind,
            recorder,
            history: HistoryStore::Wfc {
                bounds,
                width: w,
                height: h,
                keyframes: vec![WfcKeyframe {
                    cells: init_cells,
                    placed: Vec::new(),
                }],
                steps: vec![WfcStepMeta {
                    highlighted: Vec::new(),
                    highlight_kind: HighlightKind::TilePlaced,
                    propagated: Vec::new(),
                    completed_qwirkles: Vec::new(),
                    metrics: StepMetrics::default(),
                }],
            },
            events: vec![start],
            metrics: vec![MetricPoint {
                step: 0,
                tiles: 0,
                qwirkles: 0,
                compactness: 0.0,
                anchors: 0,
                entropy: 0.0,
            }],
            finished: false,
        }
    }

    /// Advances the generator by 1 step, returning `true` if a new event was recorded.
    pub fn step(&mut self) -> bool {
        if self.finished {
            return false;
        }
        let next_event = match &mut self.kind {
            EngineKind::Sim(s) => s.step(),
            EngineKind::WfcUniform(g) => g.step(),
            EngineKind::WfcAffinity(g) => g.step(),
        };
        if let Some(ev) = next_event {
            let new_idx = self.history.len();
            let (metrics_val, anchors, entropy) = match (&mut self.history, &self.kind, &ev) {
                (HistoryStore::Sim(snaps), EngineKind::Sim(s), _) => {
                    let snap = s.snapshot();
                    let m = snap.metrics;
                    let a = match &ev {
                        GenerationEvent::QwirkleTurn { anchor_count, .. } => *anchor_count,
                        _ => 0,
                    };
                    snaps.push(snap);
                    (m, a, 0.0)
                }
                (
                    HistoryStore::Wfc {
                        keyframes, steps, ..
                    },
                    kind,
                    GenerationEvent::WfcStep {
                        coord,
                        outcome,
                        entropy_before,
                        domain_deltas,
                        completed_qwirkles,
                        ..
                    },
                ) => {
                    let (grid, placed) = match kind {
                        EngineKind::WfcUniform(g) => (g.grid(), g.placed()),
                        EngineKind::WfcAffinity(g) => (g.grid(), g.placed()),
                        EngineKind::Sim(_) => unreachable!(),
                    };
                    let m = grid.structural_metrics();
                    let highlight_kind = match outcome {
                        WfcOutcome::CollapsedTile { .. } => HighlightKind::TilePlaced,
                        WfcOutcome::CollapsedEmpty => HighlightKind::SealedEmpty,
                        WfcOutcome::Contradiction { .. } => HighlightKind::Contradiction,
                    };
                    let propagated = domain_deltas
                        .iter()
                        .filter(|d| d.coord != *coord)
                        .map(|d| d.coord)
                        .collect();
                    if new_idx.is_multiple_of(WFC_KEYFRAME_STRIDE) {
                        keyframes.push(WfcKeyframe {
                            cells: grid.cells().to_vec(),
                            placed: placed.to_vec(),
                        });
                    }
                    steps.push(WfcStepMeta {
                        highlighted: vec![*coord],
                        highlight_kind,
                        propagated,
                        completed_qwirkles: completed_qwirkles.clone(),
                        metrics: m,
                    });
                    (m, 0, *entropy_before)
                }
                _ => (StepMetrics::default(), 0, 0.0),
            };
            self.metrics.push(MetricPoint {
                step: new_idx,
                tiles: metrics_val.tile_count,
                qwirkles: metrics_val.qwirkle_count,
                compactness: metrics_val.compactness,
                anchors,
                entropy,
            });
            self.recorder.on_event(&ev, None);
            self.events.push(ev);
            true
        } else {
            let snap = self.current_snapshot();
            let finish = GenerationEvent::RunFinished {
                total_steps: self.history.len().saturating_sub(1),
                total_tiles_placed: snap.metrics.tile_count,
                status: self.current_status().clone(),
                summary: json!({
                    "qwirkle_count": snap.metrics.qwirkle_count,
                    "compactness": snap.metrics.compactness,
                    "occupied_ratio": snap.metrics.occupied_ratio,
                }),
            };
            self.recorder.on_event(&finish, Some(&snap));
            self.finished = true;
            false
        }
    }

    /// Advances up to `count` steps, returning the number actually performed.
    pub fn step_many(&mut self, count: usize) -> usize {
        let mut done = 0usize;
        while done < count && self.step() {
            done += 1;
        }
        done
    }

    pub fn len(&self) -> usize {
        self.history.len()
    }

    pub fn is_empty(&self) -> bool {
        self.history.len() == 0
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn is_wfc(&self) -> bool {
        matches!(self.history, HistoryStore::Wfc { .. })
    }

    pub fn status_kind(&self) -> String {
        if !self.finished {
            return "running".to_string();
        }
        match self.current_status() {
            RunStatus::Completed => "completed".to_string(),
            RunStatus::MaxStepsReached => "max_steps_reached".to_string(),
            RunStatus::StoppedEarly => "stopped_early".to_string(),
            RunStatus::Failed { .. } => "failed".to_string(),
        }
    }

    pub fn status_reason(&self) -> String {
        if !self.finished {
            return String::new();
        }
        match self.current_status() {
            RunStatus::Failed { reason } => reason.clone(),
            _ => String::new(),
        }
    }

    pub fn generator_kind(&self) -> String {
        match &self.kind {
            EngineKind::Sim(_) => "qwirkle_sim".to_string(),
            EngineKind::WfcUniform(_) => "qwirkle_wfc_uniform".to_string(),
            EngineKind::WfcAffinity(_) => "qwirkle_wfc_affinity".to_string(),
        }
    }

    pub fn snapshot_at(&self, index: usize) -> String {
        let snap = self.snapshot_at_struct(index);
        serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn latest_snapshot_json(&self) -> String {
        self.snapshot_at(self.history.len().saturating_sub(1))
    }

    pub fn event_at(&self, index: usize) -> String {
        let idx = index.min(self.events.len().saturating_sub(1));
        serde_json::to_string(&self.events[idx]).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn metrics_series_json(&self) -> String {
        serde_json::to_string(&self.metrics).unwrap_or_else(|_| "[]".to_string())
    }

    /// Exports a Motion-Canvas-ready v2 `SimulationTrace` JSON.
    pub fn export_trace_json(&self) -> String {
        let mut rec = self.recorder.clone();
        if !self.finished {
            let snap = self.current_snapshot();
            let finish = GenerationEvent::RunFinished {
                total_steps: self.history.len().saturating_sub(1),
                total_tiles_placed: snap.metrics.tile_count,
                status: RunStatus::StoppedEarly,
                summary: json!({
                    "qwirkle_count": snap.metrics.qwirkle_count,
                    "compactness": snap.metrics.compactness,
                }),
            };
            rec.on_event(&finish, Some(&snap));
        }
        let mut trace = rec.into_trace();
        if trace.final_snapshot.is_none() {
            trace.final_snapshot =
                Some(self.snapshot_at_struct(self.history.len().saturating_sub(1)));
        }
        if trace.final_bounds.is_none() {
            trace.final_bounds = trace.final_snapshot.as_ref().and_then(|s| s.bounds);
        }
        serde_json::to_string_pretty(&trace).unwrap_or_else(|_| "{}".to_string())
    }

    /// Exports a crisp neobrutalist SVG rendered by `qwirkle-render`.
    pub fn export_svg(
        &self,
        index: usize,
        color_mode: &str,
        theme: &str,
        show_anchors: bool,
        show_wfc_domains: bool,
        show_highlights: bool,
    ) -> String {
        let snap = self.snapshot_at_struct(index);
        render_svg_with_opts(
            &snap,
            color_mode,
            theme,
            show_anchors,
            show_wfc_domains,
            show_highlights,
        )
    }

    fn current_status(&self) -> &RunStatus {
        match &self.kind {
            EngineKind::Sim(s) => s.status(),
            EngineKind::WfcUniform(g) => g.status(),
            EngineKind::WfcAffinity(g) => g.status(),
        }
    }

    fn current_snapshot(&self) -> BoardSnapshot {
        match &self.kind {
            EngineKind::Sim(s) => s.snapshot(),
            EngineKind::WfcUniform(g) => g.snapshot(),
            EngineKind::WfcAffinity(g) => g.snapshot(),
        }
    }

    fn snapshot_at_struct(&self, index: usize) -> BoardSnapshot {
        let last = self.history.len().saturating_sub(1);
        let idx = index.min(last);
        match &self.history {
            HistoryStore::Sim(snaps) => snaps[idx].clone(),
            HistoryStore::Wfc {
                bounds,
                width,
                height,
                keyframes,
                steps,
            } => {
                let kf_idx = idx / WFC_KEYFRAME_STRIDE;
                let base_idx = kf_idx * WFC_KEYFRAME_STRIDE;
                let kf = &keyframes[kf_idx];
                let mut cells = kf.cells.clone();
                let mut placed_map: HashMap<Coord, PlacedTile> =
                    kf.placed.iter().copied().map(|p| (p.coord, p)).collect();

                for ev in &self.events[(base_idx + 1)..=idx] {
                    if let GenerationEvent::WfcStep {
                        step_index,
                        outcome,
                        domain_deltas,
                        ..
                    } = ev
                    {
                        if matches!(
                            outcome,
                            WfcOutcome::Contradiction {
                                restarted: true,
                                ..
                            }
                        ) {
                            cells.fill(TileMask::ALL_STATES);
                            placed_map.clear();
                        } else {
                            for d in domain_deltas {
                                let ci = (d.coord.y as usize) * *width + (d.coord.x as usize);
                                cells[ci] = TileMask(d.after_mask);
                                if let Some(tile) = TileMask(d.after_mask).single_tile() {
                                    let replace = placed_map
                                        .get(&d.coord)
                                        .is_none_or(|existing| existing.tile != tile);
                                    if replace {
                                        placed_map.insert(
                                            d.coord,
                                            PlacedTile {
                                                coord: d.coord,
                                                tile,
                                                step_index: *step_index,
                                                player_id: None,
                                            },
                                        );
                                    }
                                } else {
                                    placed_map.remove(&d.coord);
                                }
                            }
                        }
                    }
                }

                let mut tiles: Vec<PlacedTile> = placed_map.into_values().collect();
                tiles.sort_by_key(|p| (p.coord.y, p.coord.x, p.step_index));
                let cell_domains = cells
                    .iter()
                    .enumerate()
                    .map(|(ci, &mask)| CellDomainView {
                        coord: Coord::new((ci % *width) as i32, (ci / *width) as i32),
                        mask: mask.0,
                        tile_candidates: mask.count_tiles(),
                        allows_empty: mask.allows_empty(),
                        collapsed: mask.is_collapsed(),
                    })
                    .collect();
                let meta = &steps[idx];
                debug_assert_eq!(cells.len(), *width * *height);
                BoardSnapshot {
                    step_index: idx,
                    bounds: Some(*bounds),
                    tiles,
                    anchors: Vec::new(),
                    highlighted: meta.highlighted.clone(),
                    highlight_kind: meta.highlight_kind,
                    propagated: meta.propagated.clone(),
                    completed_qwirkles: meta.completed_qwirkles.clone(),
                    cell_domains: Some(cell_domains),
                    metrics: meta.metrics,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_engine_sim_and_wfc_work_end_to_end() {
        let mut sim = WasmEngine::new_sim(4, 42, 72, 0, false);
        assert!(sim.step_many(10) > 0);
        assert!(sim.len() >= 11);
        assert_eq!(sim.status_kind(), "running");
        assert!(!sim.is_wfc());
        let trace = sim.export_trace_json();
        assert!(trace.contains("\"format_version\": 2"));
        let svg = sim.export_svg(sim.len() - 1, "organic-biome", "dark", true, false, true);
        assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"));

        let snap_json = sim.snapshot_at(sim.len() - 1);
        let trace_svg =
            render_snapshot_svg(&snap_json, "qwirkle", "light", true, false, true).unwrap();
        assert!(trace_svg.starts_with("<svg") && trace_svg.trim_end().ends_with("</svg>"));

        // Full 16x16 WFC run exercises keyframes across stride boundaries.
        let mut wfc = WasmEngine::new_wfc(16, 16, 7, 3.0, true, true, 2.5, false);
        assert!(wfc.is_wfc());
        while !wfc.is_finished() {
            wfc.step_many(64);
        }
        assert_eq!(wfc.status_kind(), "completed");
        assert!(wfc.len() > WFC_KEYFRAME_STRIDE + 2);

        let snap0 = wfc.snapshot_at_struct(0);
        assert!(snap0.tiles.is_empty());
        assert_eq!(snap0.cell_domains.as_ref().unwrap().len(), 16 * 16);

        let final_live = wfc.current_snapshot();
        let final_replayed = wfc.snapshot_at_struct(wfc.len() - 1);
        assert_eq!(final_replayed.tiles, final_live.tiles);
        assert_eq!(final_replayed.cell_domains, final_live.cell_domains);
        assert_eq!(final_replayed.metrics, final_live.metrics);

        for check_idx in [0, 1, 31, 32, 33, wfc.len() - 1] {
            let s = wfc.snapshot_at_struct(check_idx);
            assert_eq!(s.cell_domains.as_ref().unwrap().len(), 16 * 16);
            assert_eq!(s.metrics.tile_count, s.tiles.len());
        }

        let wsvg = wfc.export_svg(wfc.len() - 1, "qwirkle", "light", false, true, true);
        assert!(wsvg.starts_with("<svg"));
    }
}
