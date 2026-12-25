//! CLI entrypoint for running deterministic Qwirkle simulations, WFC generation,
//! and offline trace rendering.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use qwirkle_core::{
    BoardSnapshot, GenerationEvent, JsonLinesObserver, MetricsCsvObserver, Observer, QwirkleSim,
    RecordingObserver, SimConfig, SnapshotPolicy, TieBreak, read_trace_json, write_trace_json,
};
use qwirkle_render::{
    CameraMode, FrameExportObserver, FrameFormat, RenderColorMode, RenderOptions, Theme,
    render_trace_frames, write_png, write_svg,
};
use qwirkle_wfc::{CollapseGuide, WfcConfig, WfcGenerator, WfcSelectionMode};

#[derive(Parser)]
#[command(
    name = "qwirkle",
    version,
    about = "Qwirkle & WFC organic structure generator"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a deterministic Qwirkle simulation using the exhaustive parallel solver.
    Sim(SimArgs),
    /// Run Wave Function Collapse (WFC) on a fixed grid with sound line propagation.
    Wfc(WfcArgs),
    /// Re-render SVG/PNG images or steady-camera video frames from a saved JSON trace.
    Render(RenderArgs),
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
        RenderOptions {
            cell_size: self.cell_size,
            max_dim: self.max_dim,
            theme: self.theme.into(),
            color_mode: self.color_mode.into(),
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
        self.recorder.on_event(event, snapshot);
        if let Some(j) = &mut self.jsonl {
            j.on_event(event, snapshot);
        }
        if let Some(c) = &mut self.metrics_csv {
            c.on_event(event, snapshot);
        }
        if let Some(f) = &mut self.frames {
            f.on_event(event, snapshot);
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
    if let Some(j) = obs.jsonl.take() {
        let mut j = j;
        if let Some(err) = j.take_error() {
            bail!("JSONL write error: {err}");
        }
        j.into_inner().flush().context("failed to flush JSONL")?;
    }
    if let Some(c) = obs.metrics_csv.take() {
        let mut c = c;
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
