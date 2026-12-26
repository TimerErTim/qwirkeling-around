//! Parallel frame rendering + streaming `ffmpeg` VP9-alpha (`yuva420p`) encoder & verifier.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use anyhow::{Context, Result, bail};
use qwirkle_render::unpremultiply_rgba;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tiny_skia::Pixmap;

use crate::canvas::composite_checkerboard;

#[derive(Clone, Debug, Serialize)]
pub struct ClipSpec {
    pub id: String,
    pub chapter: String,
    pub filename: String,
    pub title: String,
    pub description: String,
    pub detail_level: String,
    pub script_beat: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub duration_secs: f32,
    pub preview_t_frac: f32,
}

impl ClipSpec {
    pub fn total_frames(&self) -> usize {
        ((self.duration_secs * self.fps as f32).round() as usize).max(1)
    }

    pub fn output_path(&self, out_dir: &Path) -> PathBuf {
        out_dir.join(&self.chapter).join(&self.filename)
    }

    pub fn preview_path(&self, out_dir: &Path) -> PathBuf {
        let stem = self
            .filename
            .strip_suffix(".webm")
            .unwrap_or(&self.filename);
        out_dir
            .join("previews")
            .join(format!("{}_{stem}.png", self.chapter))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClipRecord {
    pub id: String,
    pub chapter: String,
    pub relative_path: String,
    pub preview_path: String,
    pub title: String,
    pub description: String,
    pub detail_level: String,
    pub script_beat: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub duration_secs: f32,
    pub frames: usize,
    pub file_bytes: u64,
    pub codec: String,
    pub alpha_mode: String,
    pub elapsed_secs: f32,
}

const CHUNK_SIZE: usize = 24;

/// Encodes one clip by streaming straight-RGBA frames to `ffmpeg` `libvpx-vp9` (`yuva420p`).
pub fn encode_clip_webm<F>(
    spec: &ClipSpec,
    out_dir: &Path,
    verify: bool,
    render_frame: &F,
) -> Result<ClipRecord>
where
    F: Fn(&mut Pixmap, f32, usize) + Sync,
{
    if !spec.width.is_multiple_of(2) || !spec.height.is_multiple_of(2) {
        bail!(
            "clip {} dimensions must be even, got {}x{}",
            spec.id,
            spec.width,
            spec.height
        );
    }

    let start = Instant::now();
    let out_path = spec.output_path(out_dir);
    let preview_path = spec.preview_path(out_dir);
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Some(parent) = preview_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let total_frames = spec.total_frames();
    let preview_frame = ((total_frames.saturating_sub(1)) as f32
        * spec.preview_t_frac.clamp(0.0, 1.0))
    .round() as usize;

    let size_arg = format!("{}x{}", spec.width, spec.height);
    let fps_arg = spec.fps.to_string();

    let mut child = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &size_arg,
            "-r",
            &fps_arg,
            "-i",
            "pipe:0",
            "-c:v",
            "libvpx-vp9",
            "-pix_fmt",
            "yuva420p",
            "-auto-alt-ref",
            "0",
            "-b:v",
            "0",
            "-crf",
            "20",
            "-deadline",
            "good",
            "-cpu-used",
            "4",
            "-row-mt",
            "1",
            "-threads",
            "4",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
        ])
        .arg(&out_path)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("failed to spawn ffmpeg for {}", spec.id))?;

    let mut stdin = child.stdin.take().context("failed to open ffmpeg stdin")?;

    let byte_len = (spec.width as usize) * (spec.height as usize) * 4;
    let mut chunk_indices: Vec<usize> = Vec::with_capacity(CHUNK_SIZE);

    let mut frame_idx = 0usize;
    while frame_idx < total_frames {
        let end = (frame_idx + CHUNK_SIZE).min(total_frames);
        chunk_indices.clear();
        chunk_indices.extend(frame_idx..end);

        let rendered: Vec<(Vec<u8>, Option<Pixmap>)> = chunk_indices
            .par_iter()
            .map(|&fi| {
                let mut pm = Pixmap::new(spec.width, spec.height).expect("valid frame pixmap");
                let t = fi as f32 / spec.fps as f32;
                render_frame(&mut pm, t, fi);
                let mut rgba = Vec::with_capacity(byte_len);
                unpremultiply_rgba(&pm, &mut rgba);
                let preview = (fi == preview_frame).then(|| composite_checkerboard(&pm, 24));
                (rgba, preview)
            })
            .collect();

        for (rgba, preview) in rendered {
            if let Some(prev_pm) = preview {
                prev_pm
                    .save_png(&preview_path)
                    .map_err(|e| anyhow::anyhow!("failed saving preview {}: {e}", spec.id))?;
            }
            if let Err(e) = stdin.write_all(&rgba) {
                let _ = child.wait();
                return Err(e).with_context(|| format!("ffmpeg pipe write failed for {}", spec.id));
            }
        }
        frame_idx = end;
    }

    drop(stdin);
    let output = child
        .wait_with_output()
        .with_context(|| format!("ffmpeg wait failed for {}", spec.id))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("ffmpeg failed for {}: {stderr}", spec.id);
    }

    let file_bytes = fs::metadata(&out_path)?.len();
    let (codec, alpha_mode) = if verify {
        verify_webm_alpha(&out_path)?
    } else {
        ("unchecked".to_string(), "unchecked".to_string())
    };

    Ok(ClipRecord {
        id: spec.id.clone(),
        chapter: spec.chapter.clone(),
        relative_path: format!("{}/{}", spec.chapter, spec.filename),
        preview_path: format!(
            "previews/{}_{}.png",
            spec.chapter,
            spec.filename
                .strip_suffix(".webm")
                .unwrap_or(&spec.filename)
        ),
        title: spec.title.clone(),
        description: spec.description.clone(),
        detail_level: spec.detail_level.clone(),
        script_beat: spec.script_beat.clone(),
        width: spec.width,
        height: spec.height,
        fps: spec.fps,
        duration_secs: spec.duration_secs,
        frames: total_frames,
        file_bytes,
        codec,
        alpha_mode,
        elapsed_secs: start.elapsed().as_secs_f32(),
    })
}

pub fn verify_webm_alpha(path: &Path) -> Result<(String, String)> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=codec_name,width,height,r_frame_rate:stream_tags=alpha_mode:format=duration",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .with_context(|| format!("ffprobe failed for {}", path.display()))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        bail!("ffprobe error for {}: {stderr}", path.display());
    }
    let val: Value = serde_json::from_slice(&out.stdout)?;
    let stream = val["streams"]
        .as_array()
        .and_then(|a| a.first())
        .with_context(|| format!("no video stream in {}", path.display()))?;
    let codec = stream["codec_name"].as_str().unwrap_or("").to_string();
    let alpha_mode = stream["tags"]["alpha_mode"]
        .as_str()
        .unwrap_or("")
        .to_string();
    if codec != "vp9" {
        bail!("expected vp9 codec for {}, got {codec}", path.display());
    }
    if alpha_mode != "1" {
        bail!(
            "expected alpha_mode=1 for {}, got '{alpha_mode}'",
            path.display()
        );
    }
    Ok((codec, alpha_mode))
}
