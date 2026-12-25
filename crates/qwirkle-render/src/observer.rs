//! Streaming frame-export observer and parallel offline trace frame renderer.

use std::fs;
use std::path::{Path, PathBuf};

use qwirkle_core::{BoardSnapshot, GenerationEvent, Observer, SimulationTrace, SnapshotPolicy};
use rayon::prelude::*;

use crate::RenderError;
use crate::options::{CameraMode, FrameFormat, RenderOptions};
use crate::raster::write_png;
use crate::svg::write_svg;

/// Observer that writes numbered frame files (`frame_00000.png` / `.svg`) as snapshots arrive.
pub struct FrameExportObserver {
    out_dir: PathBuf,
    format: FrameFormat,
    opts: RenderOptions,
    policy: SnapshotPolicy,
    frame_index: usize,
    error: Option<String>,
}

impl FrameExportObserver {
    pub fn new(
        out_dir: impl Into<PathBuf>,
        format: FrameFormat,
        opts: RenderOptions,
        every: usize,
    ) -> Self {
        let policy = if every <= 1 {
            SnapshotPolicy::EveryStep
        } else {
            SnapshotPolicy::EveryN(every)
        };
        Self {
            out_dir: out_dir.into(),
            format,
            opts,
            policy,
            frame_index: 0,
            error: None,
        }
    }

    pub fn frames_written(&self) -> usize {
        self.frame_index
    }

    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }
}

impl Observer for FrameExportObserver {
    fn snapshot_policy(&self) -> SnapshotPolicy {
        self.policy
    }

    fn on_event(&mut self, _event: &GenerationEvent, snapshot: Option<&BoardSnapshot>) {
        if self.error.is_some() {
            return;
        }
        let Some(snap) = snapshot else {
            return;
        };
        if let Err(err) = write_frame(
            &self.out_dir,
            self.frame_index,
            snap,
            self.format,
            &self.opts,
        ) {
            self.error = Some(err.to_string());
            return;
        }
        self.frame_index += 1;
    }
}

fn write_frame(
    out_dir: &Path,
    frame_idx: usize,
    snapshot: &BoardSnapshot,
    format: FrameFormat,
    opts: &RenderOptions,
) -> Result<(), RenderError> {
    fs::create_dir_all(out_dir)?;
    match format {
        FrameFormat::Png => {
            let path = out_dir.join(format!("frame_{frame_idx:05}.png"));
            write_png(&path, snapshot, opts)?;
        }
        FrameFormat::Svg => {
            let path = out_dir.join(format!("frame_{frame_idx:05}.svg"));
            write_svg(&path, snapshot, opts)?;
        }
        FrameFormat::Both => {
            let png_path = out_dir.join(format!("frame_{frame_idx:05}.png"));
            let svg_path = out_dir.join(format!("frame_{frame_idx:05}.svg"));
            write_png(&png_path, snapshot, opts)?;
            write_svg(&svg_path, snapshot, opts)?;
        }
    }
    Ok(())
}

/// Renders all recorded snapshots in `trace` in parallel via `rayon`.
///
/// If `opts.camera` is [`CameraMode::FitSnapshot`], it is automatically locked to
/// `CameraMode::FixedBounds(trace.final_bounds())` so unbounded Qwirkle runs produce
/// rock-steady video frames with identical pixel dimensions.
pub fn render_trace_frames(
    trace: &SimulationTrace,
    out_dir: &Path,
    format: FrameFormat,
    mut opts: RenderOptions,
    every: usize,
) -> Result<usize, RenderError> {
    if matches!(opts.camera, CameraMode::FitSnapshot)
        && let Some(bounds) = trace.final_bounds()
    {
        opts.camera = CameraMode::FixedBounds(bounds);
    }

    let step_stride = every.max(1);
    let mut snapshots: Vec<&BoardSnapshot> = Vec::new();
    for rec in &trace.records {
        if let Some(snap) = rec.snapshot.as_ref() {
            snapshots.push(snap);
        }
    }
    if snapshots.is_empty()
        && let Some(final_snap) = trace.final_snapshot.as_ref()
    {
        snapshots.push(final_snap);
    }

    let selected: Vec<&BoardSnapshot> = snapshots
        .iter()
        .enumerate()
        .filter(|&(i, _)| i % step_stride == 0 || i + 1 == snapshots.len())
        .map(|(_, &s)| s)
        .collect();

    if selected.is_empty() {
        return Ok(0);
    }
    fs::create_dir_all(out_dir)?;

    selected
        .par_iter()
        .enumerate()
        .try_for_each(|(frame_idx, &snap)| write_frame(out_dir, frame_idx, snap, format, &opts))?;

    Ok(selected.len())
}
