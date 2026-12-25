//! WebAssembly bindings exposing live Qwirkle solver & WFC generators,
//! timeline scrubbing, SVG export, and Motion-Canvas v2 trace export for the blog viewer.

use qwirkle_core::{
    BoardSnapshot, GenerationEvent, Observer, QwirkleSim, RecordingObserver, SimConfig,
    SnapshotPolicy, TieBreak,
};
use qwirkle_render::{RenderColorMode, RenderOptions, Theme, render_svg};
use qwirkle_wfc::{AffinityGuide, UniformGuide, WfcConfig, WfcGenerator, WfcSelectionMode};
use serde::Serialize;
use serde_json::json;
use wasm_bindgen::prelude::*;

enum EngineKind {
    Sim(Box<QwirkleSim>),
    WfcUniform(Box<WfcGenerator<UniformGuide>>),
    WfcAffinity(Box<WfcGenerator<AffinityGuide>>),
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

#[wasm_bindgen]
pub struct WasmEngine {
    kind: EngineKind,
    recorder: RecordingObserver,
    snapshots: Vec<BoardSnapshot>,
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
            players: players.max(1),
            seed,
            total_stones: total_stones.max(1),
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
            snapshots: vec![snap],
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

    /// Creates a live WFC generator (`uniform` or `affinity` guide).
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
            empty_weight: empty_weight.max(0.0),
            selection_mode: if frontier {
                WfcSelectionMode::FrontierMinEntropy
            } else {
                WfcSelectionMode::GlobalMinEntropy
            },
            stop_when_frontier_empty,
            ..WfcConfig::default()
        };
        let (kind, snap) = if affinity {
            let g = WfcGenerator::affinity(cfg.clone(), line_bonus);
            let s = g.snapshot();
            (EngineKind::WfcAffinity(Box::new(g)), s)
        } else {
            let g = WfcGenerator::uniform(cfg.clone());
            let s = g.snapshot();
            (EngineKind::WfcUniform(Box::new(g)), s)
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
                "line_bonus": line_bonus,
                "stop_when_frontier_empty": cfg.stop_when_frontier_empty,
            }),
        };
        recorder.on_event(&start, None);
        Self {
            kind,
            recorder,
            snapshots: vec![snap],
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
            let snap = self.current_snapshot();
            let (anchors, entropy) = match &ev {
                GenerationEvent::QwirkleTurn { anchor_count, .. } => (*anchor_count, 0.0),
                GenerationEvent::WfcStep { entropy_before, .. } => (0, *entropy_before),
                _ => (0, 0.0),
            };
            self.metrics.push(MetricPoint {
                step: self.snapshots.len(),
                tiles: snap.metrics.tile_count,
                qwirkles: snap.metrics.qwirkle_count,
                compactness: snap.metrics.compactness,
                anchors,
                entropy,
            });
            self.recorder.on_event(&ev, None);
            self.events.push(ev);
            self.snapshots.push(snap);
            true
        } else {
            let snap = self.current_snapshot();
            let finish = GenerationEvent::RunFinished {
                total_steps: self.snapshots.len().saturating_sub(1),
                total_tiles_placed: snap.metrics.tile_count,
                status: match &self.kind {
                    EngineKind::Sim(s) => s.status().clone(),
                    EngineKind::WfcUniform(g) => g.status().clone(),
                    EngineKind::WfcAffinity(g) => g.status().clone(),
                },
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
        self.snapshots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn generator_kind(&self) -> String {
        match &self.kind {
            EngineKind::Sim(_) => "qwirkle_sim".to_string(),
            EngineKind::WfcUniform(_) => "qwirkle_wfc_uniform".to_string(),
            EngineKind::WfcAffinity(_) => "qwirkle_wfc_affinity".to_string(),
        }
    }

    pub fn snapshot_at(&self, index: usize) -> String {
        let idx = index.min(self.snapshots.len().saturating_sub(1));
        serde_json::to_string(&self.snapshots[idx]).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn latest_snapshot_json(&self) -> String {
        self.snapshot_at(self.snapshots.len().saturating_sub(1))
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
                total_steps: self.snapshots.len().saturating_sub(1),
                total_tiles_placed: snap.metrics.tile_count,
                status: qwirkle_core::RunStatus::StoppedEarly,
                summary: json!({
                    "qwirkle_count": snap.metrics.qwirkle_count,
                    "compactness": snap.metrics.compactness,
                }),
            };
            rec.on_event(&finish, Some(&snap));
        }
        let mut trace = rec.into_trace();
        if trace.final_snapshot.is_none() {
            trace.final_snapshot = self.snapshots.last().cloned();
        }
        if trace.final_bounds.is_none() {
            trace.final_bounds = trace.final_snapshot.as_ref().and_then(|s| s.bounds);
        }
        serde_json::to_string_pretty(&trace).unwrap_or_else(|_| "{}".to_string())
    }

    /// Exports a crisp Forged Neobrutalist SVG rendered by `qwirkle-render`.
    pub fn export_svg(
        &self,
        index: usize,
        color_mode: &str,
        theme: &str,
        show_anchors: bool,
        show_wfc_domains: bool,
    ) -> String {
        let idx = index.min(self.snapshots.len().saturating_sub(1));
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
            ..RenderOptions::default()
        };
        render_svg(&self.snapshots[idx], &opts)
    }

    fn current_snapshot(&self) -> BoardSnapshot {
        match &self.kind {
            EngineKind::Sim(s) => s.snapshot(),
            EngineKind::WfcUniform(g) => g.snapshot(),
            EngineKind::WfcAffinity(g) => g.snapshot(),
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
        let trace = sim.export_trace_json();
        assert!(trace.contains("\"format_version\": 2"));
        let svg = sim.export_svg(sim.len() - 1, "organic-biome", "dark", true, false);
        assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"));

        let mut wfc = WasmEngine::new_wfc(8, 8, 7, 3.0, true, true, 2.5, false);
        assert!(wfc.step_many(12) > 0);
        let snap_json = wfc.latest_snapshot_json();
        assert!(snap_json.contains("\"cell_domains\""));
        let wsvg = wfc.export_svg(wfc.len() - 1, "qwirkle", "light", false, true);
        assert!(wsvg.starts_with("<svg"));
    }
}
