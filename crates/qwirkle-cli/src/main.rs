//! CLI entrypoint for Qwirkle simulations, WFC generation, offline rendering,
//! mode-wipe animations, comparison sheets, and telemetry SVG charts.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use qwirkle_core::{
    BoardSnapshot, GenerationEvent, JsonLinesObserver, MetricsCsvObserver, Observer, QwirkleSim,
    RecordingObserver, SimConfig, SnapshotPolicy, TieBreak, event_step_info, read_trace_json,
    write_trace_json,
};
use qwirkle_render::{
    CameraMode, ChartMetric, FrameExportObserver, FrameFormat, RenderColorMode, RenderOptions,
    Theme, load_csv_series, render_comparison_png, render_mode_wipe_frames, render_trace_frames,
    write_line_chart_svg, write_png, write_svg,
};
use qwirkle_wfc::{CollapseGuide, WfcConfig, WfcGenerator, WfcSelectionMode};

#[derive(Parser)]
#[command(
    name = "qwirkle",
    version,
    about = "Qwirkle & WFC organic structure generator (Forged Neobrutalist renderer)"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a deterministic Qwirkle simulation using the exhaustive solver.
    Sim(SimArgs),
    /// Run Wave Function Collapse (WFC) on a fixed grid with sound line propagation.
    Wfc(WfcArgs),
    /// Re-render SVG/PNG images or steady/smooth-follow video frames from a saved JSON trace.
    Render(RenderArgs),
    /// Generate synchronized multi-mode wipe transition frames from a saved trace.
    Wipe(WipeArgs),
    /// Compose multiple saved traces side-by-side into one comparison PNG.
    Compare(CompareArgs),
    /// Generate a neobrutalist SVG telemetry line chart from one or more MetricsCsvObserver CSVs.
    Chart(ChartArgs),
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliTieBreak {
    Lexicographic,
    AvoidFiveLine,
}

impl From<CliTieBreak> for TieBreak {
    fn from(v: CliTieBreak) -> Self {
        match v {
            CliTieBreak::Lexicographic => TieBreak::Lexicographic,
            CliTieBreak::AvoidFiveLine => TieBreak::AvoidFiveLine,
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliWfcMode {
    Global,
    Frontier,
}

impl From<CliWfcMode> for WfcSelectionMode {
    fn from(v: CliWfcMode) -> Self {
        match v {
            CliWfcMode::Global => WfcSelectionMode::GlobalMinEntropy,
            CliWfcMode::Frontier => WfcSelectionMode::FrontierMinEntropy,
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliWfcGuide {
    Uniform,
    Affinity,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliTheme {
    Dark,
    Light,
}

impl From<CliTheme> for Theme {
    fn from(v: CliTheme) -> Self {
        match v {
            CliTheme::Dark => Theme::Dark,
            CliTheme::Light => Theme::Light,
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliColorMode {
    Qwirkle,
    AgeHeatmap,
    PlayerTerritory,
    OrganicBiome,
}

impl From<CliColorMode> for RenderColorMode {
    fn from(v: CliColorMode) -> Self {
        match v {
            CliColorMode::Qwirkle => RenderColorMode::Qwirkle,
            CliColorMode::AgeHeatmap => RenderColorMode::AgeHeatmap,
            CliColorMode::PlayerTerritory => RenderColorMode::PlayerTerritory,
            CliColorMode::OrganicBiome => RenderColorMode::OrganicBiome,
        }
    }
}

fn parse_color_mode(s: &str) -> Result<RenderColorMode> {
    match s.trim().to_ascii_lowercase().as_str() {
        "qwirkle" => Ok(RenderColorMode::Qwirkle),
        "age-heatmap" | "age_heatmap" | "age" => Ok(RenderColorMode::AgeHeatmap),
        "player-territory" | "player_territory" | "players" => Ok(RenderColorMode::PlayerTerritory),
        "organic-biome" | "organic_biome" | "biome" => Ok(RenderColorMode::OrganicBiome),
        other => bail!("unknown color mode '{other}'"),
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliCameraMode {
    Fit,
    Fixed,
    SmoothFollow,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliFrameFormat {
    Png,
    Svg,
    Both,
}

impl From<CliFrameFormat> for FrameFormat {
    fn from(v: CliFrameFormat) -> Self {
        match v {
            CliFrameFormat::Png => FrameFormat::Png,
            CliFrameFormat::Svg => FrameFormat::Svg,
            CliFrameFormat::Both => FrameFormat::Both,
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliChartMetric {
    Compactness,
    Qwirkles,
    Tiles,
    OccupiedRatio,
    Anchors,
}

impl From<CliChartMetric> for ChartMetric {
    fn from(v: CliChartMetric) -> Self {
        match v {
            CliChartMetric::Compactness => ChartMetric::Compactness,
            CliChartMetric::Qwirkles => ChartMetric::Qwirkles,
            CliChartMetric::Tiles => ChartMetric::Tiles,
            CliChartMetric::OccupiedRatio => ChartMetric::OccupiedRatio,
            CliChartMetric::Anchors => ChartMetric::Anchors,
        }
    }
}

#[derive(Args, Debug)]
struct RenderStyleArgs {
    #[arg(long, default_value_t = 48)]
    cell_size: u32,
    /// Optional maximum canvas width/height in pixels (auto-scales cell size down to min 4px).
    #[arg(long)]
    max_dim: Option<u32>,
    #[arg(long, value_enum, default_value_t = CliTheme::Dark)]
    theme: CliTheme,
    #[arg(long, value_enum, default_value_t = CliColorMode::Qwirkle)]
    color_mode: CliColorMode,
    #[arg(long, value_enum, default_value_t = CliCameraMode::Fit)]
    camera: CliCameraMode,
    #[arg(long, default_value_t = 10)]
    smooth_min_span: u32,
    #[arg(long, default_value_t = 0.16)]
    smooth_factor: f32,
    #[arg(long, default_value_t = false)]
    show_anchors: bool,
    #[arg(long, default_value_t = false)]
    show_age_border: bool,
    #[arg(long, default_value_t = false)]
    no_highlights: bool,
    #[arg(long, default_value_t = false)]
    no_wfc_domains: bool,
    #[arg(long)]
    out_svg: Option<PathBuf>,
    #[arg(long)]
    out_png: Option<PathBuf>,
    #[arg(long)]
    frames_dir: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = CliFrameFormat::Png)]
    frame_format: CliFrameFormat,
    #[arg(long, default_value_t = 1)]
    frame_every: usize,
}

impl RenderStyleArgs {
    fn to_render_options(&self) -> RenderOptions {
        let camera = match self.camera {
            CliCameraMode::Fit | CliCameraMode::Fixed => CameraMode::FitSnapshot,
            CliCameraMode::SmoothFollow => CameraMode::SmoothFollow {
                min_span: self.smooth_min_span,
                smoothing: self.smooth_factor,
            },
        };
        RenderOptions {
            cell_size: self.cell_size,
            max_dim: self.max_dim,
            theme: self.theme.into(),
            color_mode: self.color_mode.into(),
            camera,
            show_anchors: self.show_anchors,
            show_age_border: self.show_age_border,
            show_highlights: !self.no_highlights,
            show_wfc_domains: !self.no_wfc_domains,
            ..RenderOptions::default()
        }
    }
}

#[derive(Args, Debug)]
struct ExportArgs {
    #[arg(long)]
    out_json: Option<PathBuf>,
    /// Include per-step board snapshots inside `--out-json` (auto-enabled when rendering `sim` frames).
    #[arg(long, default_value_t = false)]
    include_snapshots: bool,
    #[arg(long)]
    out_jsonl: Option<PathBuf>,
    /// Stream per-step metrics (and periodic structural metrics) to a CSV file.
    #[arg(long)]
    out_metrics_csv: Option<PathBuf>,
    #[command(flatten)]
    style: RenderStyleArgs,
}

#[derive(Args, Debug)]
struct SimArgs {
    #[arg(long, default_value_t = 4)]
    players: usize,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    #[arg(long, default_value_t = 108)]
    total_stones: usize,
    #[arg(long, default_value_t = 0)]
    swap_threshold: u32,
    #[arg(long, value_enum, default_value_t = CliTieBreak::Lexicographic)]
    tie_break: CliTieBreak,
    #[arg(long)]
    max_turns: Option<usize>,
    #[command(flatten)]
    export: ExportArgs,
}

#[derive(Args, Debug)]
struct WfcArgs {
    #[arg(long, default_value_t = 16)]
    width: usize,
    #[arg(long, default_value_t = 16)]
    height: usize,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    #[arg(long, default_value_t = 6.0)]
    empty_weight: f64,
    #[arg(long, value_enum, default_value_t = CliWfcMode::Global)]
    mode: CliWfcMode,
    #[arg(long, value_enum, default_value_t = CliWfcGuide::Uniform)]
    guide: CliWfcGuide,
    /// Weight boost per adjacent committed tile when `--guide affinity` is selected.
    #[arg(long, default_value_t = 2.5)]
    line_bonus: f64,
    #[arg(long, default_value_t = false)]
    stop_when_frontier_empty: bool,
    #[arg(long, default_value_t = 64)]
    max_backtracks: usize,
    #[arg(long, default_value_t = 8)]
    max_restarts: usize,
    #[arg(long)]
    max_steps: Option<usize>,
    #[command(flatten)]
    export: ExportArgs,
}

#[derive(Args, Debug)]
struct RenderArgs {
    #[arg(long)]
    trace: PathBuf,
    #[command(flatten)]
    style: RenderStyleArgs,
}

#[derive(Args, Debug)]
struct WipeArgs {
    #[arg(long)]
    trace: PathBuf,
    #[arg(long)]
    frames_dir: PathBuf,
    #[arg(
        long,
        default_value = "qwirkle,age-heatmap,player-territory,organic-biome"
    )]
    modes: String,
    #[arg(long, default_value_t = 30)]
    transition_frames: usize,
    #[arg(long, default_value_t = 12)]
    hold_frames: usize,
    #[arg(long, default_value_t = 48)]
    cell_size: u32,
    #[arg(long)]
    max_dim: Option<u32>,
    #[arg(long, value_enum, default_value_t = CliTheme::Dark)]
    theme: CliTheme,
    #[arg(long, default_value_t = false)]
    no_highlights: bool,
}

#[derive(Args, Debug)]
struct CompareArgs {
    #[arg(long, num_args = 1..)]
    traces: Vec<PathBuf>,
    #[arg(long)]
    out_png: PathBuf,
    #[arg(long, default_value_t = 48)]
    cell_size: u32,
    #[arg(long, default_value_t = 1200)]
    max_dim: u32,
    #[arg(long, default_value_t = 24)]
    gap: u32,
    #[arg(long, value_enum, default_value_t = CliColorMode::Qwirkle)]
    color_mode: CliColorMode,
    #[arg(long, value_enum, default_value_t = CliTheme::Dark)]
    theme: CliTheme,
    #[arg(long, default_value_t = false)]
    no_highlights: bool,
}

#[derive(Args, Debug)]
struct ChartArgs {
    /// Series specs formatted as `LABEL=PATH_TO_CSV`.
    #[arg(long, num_args = 1..)]
    series: Vec<String>,
    #[arg(long, value_enum, default_value_t = CliChartMetric::Compactness)]
    metric: CliChartMetric,
    #[arg(long)]
    out_svg: PathBuf,
    #[arg(long)]
    title: Option<String>,
    #[arg(long, default_value = "Step")]
    x_label: String,
    #[arg(long, value_enum, default_value_t = CliTheme::Dark)]
    theme: CliTheme,
    #[arg(long, default_value_t = 1200)]
    width: u32,
    #[arg(long, default_value_t = 640)]
    height: u32,
}

struct CompositeObserver {
    recorder: RecordingObserver,
    jsonl: Option<JsonLinesObserver<BufWriter<File>>>,
    metrics_csv: Option<MetricsCsvObserver<BufWriter<File>>>,
    frames: Option<FrameExportObserver>,
}

impl Observer for CompositeObserver {
    fn snapshot_policy(&self) -> SnapshotPolicy {
        let mut policy = self.recorder.snapshot_policy();
        if let Some(j) = &self.jsonl {
            policy = policy.merge(j.snapshot_policy());
        }
        if let Some(c) = &self.metrics_csv {
            policy = policy.merge(c.snapshot_policy());
        }
        if let Some(f) = &self.frames {
            policy = policy.merge(f.snapshot_policy());
        }
        policy
    }

    fn on_event(&mut self, event: &GenerationEvent, snapshot: Option<&BoardSnapshot>) {
        // Dispatch snapshot strictly according to each child's own policy so CSV telemetry
        // never bloats RecordingObserver's JSON trace.
        let (step, is_final) = event_step_info(event);
        let rec_snap = if self
            .recorder
            .snapshot_policy()
            .should_capture(step, is_final)
        {
            snapshot
        } else {
            None
        };
        self.recorder.on_event(event, rec_snap);

        if let Some(j) = &mut self.jsonl {
            let s = if j.snapshot_policy().should_capture(step, is_final) {
                snapshot
            } else {
                None
            };
            j.on_event(event, s);
        }
        if let Some(c) = &mut self.metrics_csv {
            let s = if c.snapshot_policy().should_capture(step, is_final) {
                snapshot
            } else {
                None
            };
            c.on_event(event, s);
        }
        if let Some(f) = &mut self.frames {
            let s = if f.snapshot_policy().should_capture(step, is_final) {
                snapshot
            } else {
                None
            };
            f.on_event(event, s);
        }
    }
}

fn create_buffered_file(path: &PathBuf) -> Result<BufWriter<File>> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let file =
        File::create(path).with_context(|| format!("failed to create {}", path.display()))?;
    Ok(BufWriter::new(file))
}

fn open_jsonl_observer(
    path: Option<&PathBuf>,
    policy: SnapshotPolicy,
) -> Result<Option<JsonLinesObserver<BufWriter<File>>>> {
    let Some(path) = path else {
        return Ok(None);
    };
    Ok(Some(JsonLinesObserver::new(
        create_buffered_file(path)?,
        policy,
    )))
}

fn open_metrics_csv_observer(
    path: Option<&PathBuf>,
    policy: SnapshotPolicy,
) -> Result<Option<MetricsCsvObserver<BufWriter<File>>>> {
    let Some(path) = path else {
        return Ok(None);
    };
    Ok(Some(MetricsCsvObserver::new(
        create_buffered_file(path)?,
        policy,
    )))
}

fn flush_sinks(obs: &mut CompositeObserver) -> Result<()> {
    if let Some(mut j) = obs.jsonl.take() {
        if let Some(err) = j.take_error() {
            bail!("JSONL write error: {err}");
        }
        j.into_inner().flush().context("failed to flush JSONL")?;
    }
    if let Some(mut c) = obs.metrics_csv.take() {
        if let Some(err) = c.take_error() {
            bail!("CSV metrics write error: {err}");
        }
        c.into_inner()
            .flush()
            .context("failed to flush metrics CSV")?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Sim(args) => run_sim(args),
        Command::Wfc(args) => run_wfc(args),
        Command::Render(args) => run_render(args),
        Command::Wipe(args) => run_wipe(args),
        Command::Compare(args) => run_compare(args),
        Command::Chart(args) => run_chart(args),
    }
}

fn run_sim(args: SimArgs) -> Result<()> {
    let start = Instant::now();
    let style = &args.export.style;
    let frame_every = style.frame_every.max(1);
    let record_policy = if args.export.include_snapshots || style.frames_dir.is_some() {
        if style.frames_dir.is_some() && !args.export.include_snapshots && frame_every > 1 {
            SnapshotPolicy::EveryN(frame_every)
        } else {
            SnapshotPolicy::EveryStep
        }
    } else {
        SnapshotPolicy::FinalOnly
    };

    let jsonl_policy = if args.export.include_snapshots {
        SnapshotPolicy::EveryStep
    } else {
        SnapshotPolicy::FinalOnly
    };
    let csv_policy = if args.export.include_snapshots {
        SnapshotPolicy::EveryStep
    } else {
        SnapshotPolicy::EveryN(25)
    };

    let mut obs = CompositeObserver {
        recorder: RecordingObserver::new(record_policy),
        jsonl: open_jsonl_observer(args.export.out_jsonl.as_ref(), jsonl_policy)?,
        metrics_csv: open_metrics_csv_observer(args.export.out_metrics_csv.as_ref(), csv_policy)?,
        frames: None,
    };

    let mut sim = QwirkleSim::new(SimConfig {
        players: args.players,
        seed: args.seed,
        total_stones: args.total_stones,
        swap_threshold: args.swap_threshold,
        tie_break: args.tie_break.into(),
        max_turns: args.max_turns,
        ..SimConfig::default()
    });
    sim.run_with_observer(&mut obs);
    flush_sinks(&mut obs)?;

    let trace = obs.recorder.into_trace();
    let final_snap = trace
        .final_snapshot
        .clone()
        .unwrap_or_else(|| sim.snapshot());

    if let Some(path) = &args.export.out_json {
        write_trace_json(path, &trace)?;
    }

    let render_opts = style.to_render_options();
    if let Some(path) = &style.out_svg {
        write_svg(path, &final_snap, &render_opts)?;
    }
    if let Some(path) = &style.out_png {
        write_png(path, &final_snap, &render_opts)?;
    }
    let frames_written = if let Some(dir) = &style.frames_dir {
        let stride = if args.export.include_snapshots {
            frame_every
        } else {
            1
        };
        render_trace_frames(&trace, dir, style.frame_format.into(), render_opts, stride)?
    } else {
        0
    };

    let m = &final_snap.metrics;
    println!(
        "sim completed in {:.3}s: turns={} tiles={} qwirkles={} compactness={:.3} scores={:?} frames={}",
        start.elapsed().as_secs_f64(),
        sim.turn_index(),
        m.tile_count,
        m.qwirkle_count,
        m.compactness,
        sim.scores(),
        frames_written
    );
    Ok(())
}

fn run_wfc(args: WfcArgs) -> Result<()> {
    let cfg = WfcConfig {
        width: args.width,
        height: args.height,
        seed: args.seed,
        empty_weight: args.empty_weight,
        selection_mode: args.mode.into(),
        max_backtracks: args.max_backtracks,
        max_restarts: args.max_restarts,
        max_steps: args.max_steps,
        stop_when_frontier_empty: args.stop_when_frontier_empty,
    };
    match args.guide {
        CliWfcGuide::Uniform => {
            let mut wfc = WfcGenerator::uniform(cfg);
            execute_wfc(&mut wfc, &args)
        }
        CliWfcGuide::Affinity => {
            let mut wfc = WfcGenerator::affinity(cfg, args.line_bonus);
            execute_wfc(&mut wfc, &args)
        }
    }
}

fn execute_wfc<G: CollapseGuide>(wfc: &mut WfcGenerator<G>, args: &WfcArgs) -> Result<()> {
    let start = Instant::now();
    let style = &args.export.style;
    let frame_every = style.frame_every.max(1);
    let record_policy = if args.export.include_snapshots {
        SnapshotPolicy::EveryStep
    } else {
        SnapshotPolicy::FinalOnly
    };
    let csv_policy = if args.export.include_snapshots {
        SnapshotPolicy::EveryStep
    } else {
        SnapshotPolicy::EveryN(25)
    };

    let frames = style.frames_dir.as_ref().map(|dir| {
        let mut opts = style.to_render_options();
        opts.camera = CameraMode::FixedBounds(wfc.grid().bounds());
        FrameExportObserver::new(dir, style.frame_format.into(), opts, frame_every)
    });

    let mut obs = CompositeObserver {
        recorder: RecordingObserver::new(record_policy),
        jsonl: open_jsonl_observer(args.export.out_jsonl.as_ref(), record_policy)?,
        metrics_csv: open_metrics_csv_observer(args.export.out_metrics_csv.as_ref(), csv_policy)?,
        frames,
    };
    wfc.run_with_observer(&mut obs);
    flush_sinks(&mut obs)?;

    let frames_written = if let Some(mut f) = obs.frames {
        if let Some(err) = f.take_error() {
            bail!("frame export error: {err}");
        }
        f.frames_written()
    } else {
        0
    };

    let trace = obs.recorder.into_trace();
    let final_snap = trace
        .final_snapshot
        .clone()
        .unwrap_or_else(|| wfc.snapshot());

    if let Some(path) = &args.export.out_json {
        write_trace_json(path, &trace)?;
    }
    let render_opts = style.to_render_options();
    if let Some(path) = &style.out_svg {
        write_svg(path, &final_snap, &render_opts)?;
    }
    if let Some(path) = &style.out_png {
        write_png(path, &final_snap, &render_opts)?;
    }

    let m = &final_snap.metrics;
    println!(
        "wfc {:?} in {:.3}s: steps={} tiles={} qwirkles={} compactness={:.3} backtracks={} restarts={} frames={}",
        wfc.status(),
        start.elapsed().as_secs_f64(),
        wfc.step_index(),
        m.tile_count,
        m.qwirkle_count,
        m.compactness,
        wfc.total_backtracks(),
        wfc.restart_count(),
        frames_written
    );
    Ok(())
}

fn run_render(args: RenderArgs) -> Result<()> {
    let start = Instant::now();
    let trace = read_trace_json(&args.trace)
        .with_context(|| format!("failed to load trace {}", args.trace.display()))?;
    let opts = args.style.to_render_options();

    let final_snap = trace
        .final_snapshot
        .as_ref()
        .or_else(|| trace.records.iter().rev().find_map(|r| r.snapshot.as_ref()));

    if let Some(path) = &args.style.out_svg {
        let snap = final_snap.context("trace contains no snapshots to render")?;
        write_svg(path, snap, &opts)?;
    }
    if let Some(path) = &args.style.out_png {
        let snap = final_snap.context("trace contains no snapshots to render")?;
        write_png(path, snap, &opts)?;
    }
    let frames_written = if let Some(dir) = &args.style.frames_dir {
        render_trace_frames(
            &trace,
            dir,
            args.style.frame_format.into(),
            opts,
            args.style.frame_every,
        )?
    } else {
        0
    };

    println!(
        "rendered trace '{}' in {:.3}s (seed={}, records={}, frames={frames_written})",
        trace.generator,
        start.elapsed().as_secs_f64(),
        trace.seed,
        trace.records.len()
    );
    Ok(())
}

fn run_wipe(args: WipeArgs) -> Result<()> {
    let start = Instant::now();
    let trace = read_trace_json(&args.trace)
        .with_context(|| format!("failed to load trace {}", args.trace.display()))?;
    let snap = trace
        .final_snapshot
        .as_ref()
        .or_else(|| trace.records.iter().rev().find_map(|r| r.snapshot.as_ref()))
        .context("trace contains no snapshot to wipe")?;

    let modes: Vec<RenderColorMode> = args
        .modes
        .split(',')
        .map(parse_color_mode)
        .collect::<Result<_>>()?;
    let opts = RenderOptions {
        cell_size: args.cell_size,
        max_dim: args.max_dim,
        theme: args.theme.into(),
        show_highlights: !args.no_highlights,
        ..RenderOptions::default()
    };
    let frames = render_mode_wipe_frames(
        snap,
        &modes,
        &args.frames_dir,
        &opts,
        args.transition_frames,
        args.hold_frames,
    )?;
    println!(
        "wipe completed in {:.3}s: modes={} frames={frames} dir={}",
        start.elapsed().as_secs_f64(),
        modes.len(),
        args.frames_dir.display()
    );
    Ok(())
}

fn run_compare(args: CompareArgs) -> Result<()> {
    let start = Instant::now();
    if args.traces.is_empty() {
        bail!("--traces requires at least one trace JSON path");
    }
    let mut loaded = Vec::with_capacity(args.traces.len());
    for path in &args.traces {
        loaded.push(
            read_trace_json(path).with_context(|| format!("failed to load {}", path.display()))?,
        );
    }
    let mut snaps = Vec::with_capacity(loaded.len());
    for (trace, path) in loaded.iter().zip(args.traces.iter()) {
        let snap = trace
            .final_snapshot
            .as_ref()
            .or_else(|| trace.records.iter().rev().find_map(|r| r.snapshot.as_ref()))
            .with_context(|| format!("trace {} contains no snapshot", path.display()))?;
        snaps.push(snap);
    }
    let opts = RenderOptions {
        cell_size: args.cell_size,
        max_dim: Some(args.max_dim),
        theme: args.theme.into(),
        color_mode: args.color_mode.into(),
        show_highlights: !args.no_highlights,
        ..RenderOptions::default()
    };
    render_comparison_png(&snaps, &args.out_png, &opts, args.gap)?;
    println!(
        "comparison sheet written in {:.3}s: panels={} out={}",
        start.elapsed().as_secs_f64(),
        snaps.len(),
        args.out_png.display()
    );
    Ok(())
}

fn run_chart(args: ChartArgs) -> Result<()> {
    let start = Instant::now();
    let metric: ChartMetric = args.metric.into();
    if args.series.is_empty() {
        bail!("--series requires at least one LABEL=CSV_PATH argument");
    }
    let mut series = Vec::with_capacity(args.series.len());
    for spec in &args.series {
        let (label, path_str) = spec
            .split_once('=')
            .with_context(|| format!("expected LABEL=PATH, got '{spec}'"))?;
        series.push(load_csv_series(
            PathBuf::from(path_str).as_path(),
            label,
            metric,
        )?);
    }
    let title = args.title.unwrap_or_else(|| metric.label().to_string());
    write_line_chart_svg(
        &args.out_svg,
        &title,
        &args.x_label,
        metric.label(),
        &series,
        args.theme.into(),
        args.width,
        args.height,
    )?;
    println!(
        "chart written in {:.3}s: series={} out={}",
        start.elapsed().as_secs_f64(),
        series.len(),
        args.out_svg.display()
    );
    Ok(())
}
