//! Streaming frame-export observer and parallel offline trace frame renderer
//! supporting both `FixedBounds` and smoothly-eased `SmoothFollow` video cameras.

use std::fs;
use std::path::{Path, PathBuf};

use qwirkle_core::{
    BoardSnapshot, Bounds, Coord, GenerationEvent, Observer, SimulationTrace, SnapshotPolicy,
};
#[cfg(feature = "parallel")]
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

/// Computes per-frame smoothly-eased `CameraMode::FloatRect` values for `SmoothFollow`.
fn compute_smooth_cameras(
    selected: &[&BoardSnapshot],
    final_bounds: Bounds,
    min_span: u32,
    smoothing: f32,
    opts: &RenderOptions,
) -> Vec<CameraMode> {
    let pad = opts.padding_cells.max(0);
    let fb = final_bounds.padded(pad);
    let max_dim = opts.max_dim.unwrap_or(1280).max(256) as f32;
    let aspect = (fb.width() as f32 / fb.height().max(1) as f32).clamp(0.4, 2.5);
    let (mut width_px, mut height_px) = if aspect >= 1.0 {
        (max_dim as u32, (max_dim / aspect).round() as u32)
    } else {
        ((max_dim * aspect).round() as u32, max_dim as u32)
    };
    // Ensure even dimensions for H.264 `yuv420p` compatibility.
    width_px = (width_px / 2 * 2).max(64);
    height_px = (height_px / 2 * 2).max(64);

    let alpha = smoothing.clamp(0.02, 1.0);
    let min_s = min_span.max(4) as f32;

    let first_b = selected
        .first()
        .and_then(|s| s.bounds)
        .unwrap_or(Bounds::single(Coord::new(0, 0)))
        .padded(pad);
    let mut cx = (first_b.min_x + first_b.max_x + 1) as f32 * 0.5;
    let mut cy = (first_b.min_y + first_b.max_y + 1) as f32 * 0.5;
    let mut span_x = (first_b.width() as f32).max(min_s);
    let mut span_y = (first_b.height() as f32).max(min_s);

    let mut cameras = Vec::with_capacity(selected.len());
    for snap in selected {
        let b = snap.bounds.unwrap_or(final_bounds).padded(pad);
        let tcx = (b.min_x + b.max_x + 1) as f32 * 0.5;
        let tcy = (b.min_y + b.max_y + 1) as f32 * 0.5;
        let tsx = (b.width() as f32).max(min_s);
        let tsy = (b.height() as f32).max(min_s);

        cx += (tcx - cx) * alpha;
        cy += (tcy - cy) * alpha;
        span_x += (tsx - span_x) * alpha;
        span_y += (tsy - span_y) * alpha;

        cameras.push(CameraMode::FloatRect {
            min_x: cx - span_x * 0.5,
            min_y: cy - span_y * 0.5,
            span_x,
            span_y,
            width_px,
            height_px,
        });
    }
    cameras
}

/// Renders all recorded snapshots in `trace` (in parallel when the `parallel` feature is enabled).
///
/// - `CameraMode::FitSnapshot` locks to `CameraMode::FixedBounds(trace.final_bounds())`.
/// - `CameraMode::SmoothFollow` computes smoothly eased `FloatRect` framing per frame at a fixed resolution.
pub fn render_trace_frames(
    trace: &SimulationTrace,
    out_dir: &Path,
    format: FrameFormat,
    mut opts: RenderOptions,
    every: usize,
) -> Result<usize, RenderError> {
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

    let per_frame_cameras: Option<Vec<CameraMode>> = match opts.camera {
        CameraMode::SmoothFollow {
            min_span,
            smoothing,
        } => {
            let fb = trace
                .final_bounds()
                .unwrap_or(Bounds::single(Coord::new(0, 0)));
            Some(compute_smooth_cameras(
                &selected, fb, min_span, smoothing, &opts,
            ))
        }
        CameraMode::FitSnapshot => {
            if let Some(bounds) = trace.final_bounds() {
                opts.camera = CameraMode::FixedBounds(bounds);
            }
            None
        }
        _ => None,
    };

    let render_one = |frame_idx: usize, snap: &BoardSnapshot| -> Result<(), RenderError> {
        if let Some(cams) = &per_frame_cameras {
            let mut local_opts = opts.clone();
            local_opts.camera = cams[frame_idx];
            write_frame(out_dir, frame_idx, snap, format, &local_opts)
        } else {
            write_frame(out_dir, frame_idx, snap, format, &opts)
        }
    };

    #[cfg(feature = "parallel")]
    selected
        .par_iter()
        .enumerate()
        .try_for_each(|(idx, &snap)| render_one(idx, snap))?;

    #[cfg(not(feature = "parallel"))]
    for (idx, &snap) in selected.iter().enumerate() {
        render_one(idx, snap)?;
    }

    Ok(selected.len())
}
