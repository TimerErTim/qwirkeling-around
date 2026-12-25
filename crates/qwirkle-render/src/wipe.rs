//! Synchronized multi-mode wipe frame generator with brutalist pitch-ink & Ring-Gold blade.

use std::fs;
use std::path::Path;

use qwirkle_core::BoardSnapshot;
#[cfg(feature = "parallel")]
use rayon::prelude::*;
use tiny_skia::{Pixmap, Rect};

use crate::RenderError;
use crate::options::RenderOptions;
use crate::palette::{Palette, RenderColorMode};
use crate::raster::render_png_pixmap;

/// Generates smooth cubic-eased transition wipe frames cycling through `modes` on the same snapshot.
pub fn render_mode_wipe_frames(
    snapshot: &BoardSnapshot,
    modes: &[RenderColorMode],
    out_dir: &Path,
    opts: &RenderOptions,
    frames_per_transition: usize,
    hold_frames: usize,
) -> Result<usize, RenderError> {
    if modes.is_empty() {
        return Ok(0);
    }
    fs::create_dir_all(out_dir)?;

    let mut rendered: Vec<Pixmap> = Vec::with_capacity(modes.len());
    for &mode in modes {
        let mut local = opts.clone();
        local.color_mode = mode;
        rendered.push(render_png_pixmap(snapshot, &local)?);
    }

    enum FrameJob {
        Hold {
            mode_idx: usize,
        },
        Wipe {
            from_idx: usize,
            to_idx: usize,
            t: f32,
        },
    }

    let mut jobs = Vec::new();
    for i in 0..modes.len() {
        for _ in 0..hold_frames {
            jobs.push(FrameJob::Hold { mode_idx: i });
        }
        if i + 1 < modes.len() {
            let steps = frames_per_transition.max(1);
            for s in 1..=steps {
                let raw_t = s as f32 / steps as f32;
                let eased = cubic_in_out(raw_t);
                jobs.push(FrameJob::Wipe {
                    from_idx: i,
                    to_idx: i + 1,
                    t: eased,
                });
            }
        }
    }

    let pal = Palette::for_theme(opts.theme);
    let render_job = |frame_idx: usize, job: &FrameJob| -> Result<(), RenderError> {
        let path = out_dir.join(format!("frame_{frame_idx:05}.png"));
        match *job {
            FrameJob::Hold { mode_idx } => {
                rendered[mode_idx]
                    .save_png(&path)
                    .map_err(|e| RenderError::Png(e.to_string()))?;
            }
            FrameJob::Wipe {
                from_idx,
                to_idx,
                t,
            } => {
                let frame = composite_wipe(&rendered[from_idx], &rendered[to_idx], t, pal)?;
                frame
                    .save_png(&path)
                    .map_err(|e| RenderError::Png(e.to_string()))?;
            }
        }
        Ok(())
    };

    #[cfg(feature = "parallel")]
    jobs.par_iter()
        .enumerate()
        .try_for_each(|(idx, job)| render_job(idx, job))?;

    #[cfg(not(feature = "parallel"))]
    for (idx, job) in jobs.iter().enumerate() {
        render_job(idx, job)?;
    }

    Ok(jobs.len())
}

fn cubic_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
    }
}

fn composite_wipe(a: &Pixmap, b: &Pixmap, t: f32, pal: Palette) -> Result<Pixmap, RenderError> {
    let w = a.width();
    let h = a.height();
    let mut out = Pixmap::new(w, h).ok_or(RenderError::InvalidDimensions {
        width: w,
        height: h,
    })?;
    let a_px = a.data();
    let b_px = b.data();
    let out_px = out.data_mut();

    // Bold diagonal brutalist slash (`skew = 0.08`).
    let skew = w as f32 * 0.08;
    let sweep_base = -skew + t * (w as f32 + skew * 2.0);
    let h_f = h.max(1) as f32;
    let row_stride = (w as usize) * 4;

    for y in 0..h {
        let y_norm = y as f32 / h_f;
        let split_x = (sweep_base + (0.5 - y_norm) * skew * 2.0).clamp(0.0, w as f32) as usize;
        let row_start = (y as usize) * row_stride;
        let split_byte = row_start + split_x * 4;
        let row_end = row_start + row_stride;
        out_px[row_start..split_byte].copy_from_slice(&b_px[row_start..split_byte]);
        out_px[split_byte..row_end].copy_from_slice(&a_px[split_byte..row_end]);
    }

    // 10px pitch-ink outer slash framing a 4px solid Ring-Gold inner blade.
    let mut ink_paint = tiny_skia::Paint::default();
    ink_paint.set_color(crate::raster::skia_color(pal.ink, 1.0));
    let mut gold_paint = tiny_skia::Paint::default();
    gold_paint.set_color(crate::raster::skia_color(pal.highlight, 1.0));
    let id = tiny_skia::Transform::identity();

    for y in (0..h).step_by(2) {
        let y_norm = y as f32 / h_f;
        let sx = sweep_base + (0.5 - y_norm) * skew * 2.0;
        if let Some(outer) = Rect::from_xywh(sx - 5.0, y as f32, 10.0, 2.5) {
            out.fill_rect(outer, &ink_paint, id, None);
        }
        if let Some(blade) = Rect::from_xywh(sx - 2.0, y as f32, 4.0, 2.5) {
            out.fill_rect(blade, &gold_paint, id, None);
        }
    }

    Ok(out)
}
