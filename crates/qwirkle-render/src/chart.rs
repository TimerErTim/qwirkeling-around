//! Neobrutalist stat-sheet SVG line charts built directly from `MetricsCsvObserver` CSV files.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::RenderError;
use crate::palette::{Palette, Rgb, Theme};

/// Telemetry metric column extracted from a `MetricsCsvObserver` CSV file.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartMetric {
    Compactness,
    Qwirkles,
    Tiles,
    OccupiedRatio,
    Anchors,
}

impl ChartMetric {
    pub fn column_index(self) -> usize {
        match self {
            ChartMetric::Compactness => 12,
            ChartMetric::Qwirkles => 3,
            ChartMetric::Tiles => 2,
            ChartMetric::OccupiedRatio => 11,
            ChartMetric::Anchors => 5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ChartMetric::Compactness => "COMPACTNESS (4A / P)",
            ChartMetric::Qwirkles => "QWIRKLES COMPLETED",
            ChartMetric::Tiles => "TILES PLACED",
            ChartMetric::OccupiedRatio => "OCCUPIED BOUNDING RATIO",
            ChartMetric::Anchors => "FRONTIER ANCHOR COUNT",
        }
    }
}

/// Named polyline series for [`render_line_chart_svg`].
#[derive(Clone, Debug)]
pub struct ChartSeries {
    pub label: String,
    pub points: Vec<(f64, f64)>,
}

/// Parses a `MetricsCsvObserver` CSV file into a [`ChartSeries`] for `metric`.
pub fn load_csv_series(
    path: &Path,
    label: &str,
    metric: ChartMetric,
) -> Result<ChartSeries, RenderError> {
    let text = fs::read_to_string(path)?;
    let col = metric.column_index();
    let mut points = Vec::new();
    for (line_idx, line) in text.lines().enumerate() {
        if line_idx == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split(',').collect();
        if cols.len() <= col {
            continue;
        }
        let raw_y = cols[col].trim();
        if raw_y.is_empty() {
            continue;
        }
        let (Ok(x), Ok(y)) = (cols[0].trim().parse::<f64>(), raw_y.parse::<f64>()) else {
            continue;
        };
        if x.is_finite() && y.is_finite() {
            points.push((x, y));
        }
    }
    if points.is_empty() {
        return Err(RenderError::Chart(format!(
            "no data points for {:?} in {}",
            metric,
            path.display()
        )));
    }
    Ok(ChartSeries {
        label: label.to_string(),
        points,
    })
}

/// Renders a neobrutalist stat-sheet SVG line chart matching Dark/Light themes.
pub fn render_line_chart_svg(
    title: &str,
    x_label: &str,
    y_label: &str,
    series: &[ChartSeries],
    theme: Theme,
    width: u32,
    height: u32,
) -> String {
    let pal = Palette::for_theme(theme);
    let w = width.max(360) as f64;
    let h = height.max(260) as f64;
    let card_m = 10.0;
    let card_w = w - card_m * 2.0 - 6.0;
    let card_h = h - card_m * 2.0 - 6.0;

    let pad_l = 92.0;
    let pad_r = 42.0;
    let pad_t = 96.0;
    let pad_b = 68.0;
    let plot_w = (w - pad_l - pad_r).max(1.0);
    let plot_h = (h - pad_t - pad_b).max(1.0);

    let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_y, mut max_y) = (0.0f64, f64::NEG_INFINITY);
    for s in series {
        for &(x, y) in &s.points {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    if !min_x.is_finite() || max_x <= min_x {
        min_x = 0.0;
        max_x = 1.0;
    }
    if !max_y.is_finite() || max_y <= min_y {
        max_y = min_y + 1.0;
    }
    let y_pad = (max_y - min_y) * 0.08;
    let y_lo = if min_y < 0.0 { min_y - y_pad } else { min_y };
    let y_hi = max_y + y_pad;

    let map_x = |x: f64| pad_l + ((x - min_x) / (max_x - min_x)) * plot_w;
    let map_y = |y: f64| pad_t + plot_h - ((y - y_lo) / (y_hi - y_lo)) * plot_h;

    let ink_hex = pal.ink.to_hex();
    let shadow_hex = pal.shadow.to_hex();
    let bg_hex = pal.bg_base.to_hex();
    let grid_hex = pal.grid_line.to_hex();
    let text_hex = pal.text_primary.to_hex();
    let muted_hex = pal.text_muted.to_hex();

    let mut out = String::with_capacity(4096);
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" font-family="'JetBrains Mono', 'Space Grotesk', ui-monospace, monospace">"#
    );
    let _ = writeln!(out, r#"<rect width="100%" height="100%" fill="{bg_hex}"/>"#);
    // Hard (+6, +6) offset shadow + thick 3px ink outer frame.
    let _ = writeln!(
        out,
        r#"<rect x="{:.1}" y="{:.1}" width="{card_w:.1}" height="{card_h:.1}" fill="{shadow_hex}"/>"#,
        card_m + 6.0,
        card_m + 6.0
    );
    let _ = writeln!(
        out,
        r#"<rect x="{card_m:.1}" y="{card_m:.1}" width="{card_w:.1}" height="{card_h:.1}" fill="{bg_hex}" stroke="{ink_hex}" stroke-width="3"/>"#,
    );

    // Bold gold accent strip at top of stat card.
    let _ = writeln!(
        out,
        r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="8" fill="{}"/>"#,
        card_m + 1.5,
        card_m + 1.5,
        card_w - 3.0,
        pal.highlight.to_hex()
    );

    // Uppercase brutalist title.
    let _ = writeln!(
        out,
        r#"<text x="{pad_l:.1}" y="48" fill="{text_hex}" font-size="20" font-weight="800" letter-spacing="0.06em">{}</text>"#,
        escape_xml(&title.to_uppercase())
    );

    // Legend badges with 2px offset shadow.
    let mut lx = pad_l;
    let ly = 60.0;
    for (idx, s) in series.iter().enumerate() {
        let color: Rgb = Palette::player_color(Some(idx));
        let hex = color.to_hex();
        let label_upper = s.label.to_uppercase();
        let badge_w = 28.0 + (label_upper.len() as f64) * 7.8;
        let _ = writeln!(
            out,
            r#"<rect x="{:.1}" y="{:.1}" width="{badge_w:.1}" height="22" fill="{shadow_hex}"/>"#,
            lx + 2.0,
            ly + 2.0
        );
        let _ = writeln!(
            out,
            r#"<rect x="{lx:.1}" y="{ly:.1}" width="{badge_w:.1}" height="22" fill="{bg_hex}" stroke="{ink_hex}" stroke-width="1.8"/>"#,
        );
        let _ = writeln!(
            out,
            r#"<rect x="{:.1}" y="{:.1}" width="10" height="10" fill="{hex}" stroke="{ink_hex}" stroke-width="1.2"/>"#,
            lx + 6.0,
            ly + 6.0
        );
        let _ = writeln!(
            out,
            r#"<text x="{:.1}" y="{:.1}" fill="{text_hex}" font-size="11" font-weight="700">{}</text>"#,
            lx + 21.0,
            ly + 15.0,
            escape_xml(&label_upper)
        );
        lx += badge_w + 12.0;
    }

    // Dashed horizontal guide rules + Y ticks.
    let y_ticks = 5;
    for i in 0..=y_ticks {
        let frac = i as f64 / y_ticks as f64;
        let val = y_lo + frac * (y_hi - y_lo);
        let py = map_y(val);
        let _ = writeln!(
            out,
            r#"<line x1="{pad_l:.1}" y1="{py:.1}" x2="{:.1}" y2="{py:.1}" stroke="{grid_hex}" stroke-dasharray="6,4" stroke-width="1.2"/>"#,
            pad_l + plot_w
        );
        let lbl = if y_hi >= 100.0 {
            format!("{val:.0}")
        } else {
            format!("{val:.2}")
        };
        let _ = writeln!(
            out,
            r#"<text x="{:.1}" y="{:.1}" text-anchor="end" fill="{muted_hex}" font-size="11" font-weight="700">{lbl}</text>"#,
            pad_l - 12.0,
            py + 4.0
        );
    }

    // Hard L-axes.
    let _ = writeln!(
        out,
        r#"<path d="M{pad_l:.1},{pad_t:.1} L{pad_l:.1},{:.1} L{:.1},{:.1}" fill="none" stroke="{ink_hex}" stroke-width="2.5"/>"#,
        pad_t + plot_h,
        pad_l + plot_w,
        pad_t + plot_h
    );

    if y_lo < 0.0 && y_hi > 0.0 {
        let py0 = map_y(0.0);
        let _ = writeln!(
            out,
            r#"<line x1="{pad_l:.1}" y1="{py0:.1}" x2="{:.1}" y2="{py0:.1}" stroke="{text_hex}" stroke-dasharray="4,3" stroke-width="1.6"/>"#,
            pad_l + plot_w
        );
    }

    // X ticks.
    let x_ticks = 5;
    for i in 0..=x_ticks {
        let frac = i as f64 / x_ticks as f64;
        let val = min_x + frac * (max_x - min_x);
        let px = map_x(val);
        let _ = writeln!(
            out,
            r#"<text x="{px:.1}" y="{:.1}" text-anchor="middle" fill="{muted_hex}" font-size="11" font-weight="700">{val:.0}</text>"#,
            pad_t + plot_h + 22.0
        );
    }

    // Axis labels (uppercase monospace).
    let _ = writeln!(
        out,
        r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" fill="{text_hex}" font-size="12" font-weight="700" letter-spacing="0.06em">{}</text>"#,
        pad_l + plot_w * 0.5,
        h - 24.0,
        escape_xml(&x_label.to_uppercase())
    );
    let _ = writeln!(
        out,
        r#"<text transform="translate(30, {:.1}) rotate(-90)" text-anchor="middle" fill="{text_hex}" font-size="12" font-weight="700" letter-spacing="0.06em">{}</text>"#,
        pad_t + plot_h * 0.5,
        escape_xml(&y_label.to_uppercase())
    );

    // Chunky 3px polylines + square endpoint markers.
    for (idx, s) in series.iter().enumerate() {
        let color = Palette::player_color(Some(idx)).to_hex();
        let pts: Vec<String> = s
            .points
            .iter()
            .map(|&(x, y)| format!("{:.1},{:.1}", map_x(x), map_y(y)))
            .collect();
        let _ = writeln!(
            out,
            r#"<polyline points="{}" fill="none" stroke="{ink_hex}" stroke-width="5" stroke-linejoin="miter"/>"#,
            pts.join(" ")
        );
        let _ = writeln!(
            out,
            r#"<polyline points="{}" fill="none" stroke="{color}" stroke-width="3" stroke-linejoin="miter"/>"#,
            pts.join(" ")
        );
        if let Some(&(lx_v, ly_v)) = s.points.last() {
            let ex = map_x(lx_v);
            let ey = map_y(ly_v);
            let _ = writeln!(
                out,
                r#"<rect x="{:.1}" y="{:.1}" width="8" height="8" fill="{color}" stroke="{ink_hex}" stroke-width="1.8"/>"#,
                ex - 4.0,
                ey - 4.0
            );
        }
    }

    let _ = writeln!(out, "</svg>");
    out
}

/// Writes a line chart SVG to `path`, creating parent directories as needed.
#[allow(clippy::too_many_arguments)]
pub fn write_line_chart_svg(
    path: &Path,
    title: &str,
    x_label: &str,
    y_label: &str,
    series: &[ChartSeries],
    theme: Theme,
    width: u32,
    height: u32,
) -> Result<(), RenderError> {
    qwirkle_core::ensure_parent_dir(path)?;
    let svg = render_line_chart_svg(title, x_label, y_label, series, theme, width, height);
    fs::write(path, svg)?;
    Ok(())
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
