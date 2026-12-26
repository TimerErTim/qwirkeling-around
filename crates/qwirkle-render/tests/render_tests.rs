use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use qwirkle_core::{
    BoardSnapshot, Bounds, CellDomainView, Color, Coord, GenerationEvent, PlacedTile, RunStatus,
    Shape, SimulationTrace, Tile, TileMask, TraceRecord,
};
use qwirkle_render::{
    CameraMode, ChartSeries, FrameFormat, RenderColorMode, RenderOptions, Theme,
    render_comparison_png, render_line_chart_svg, render_mode_wipe_frames, render_png_pixmap,
    render_svg, render_trace_frames, unpremultiply_rgba, write_png, write_svg,
};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("qwirkle_render_{tag}_{nanos}"))
}

fn sample_snapshot(with_domains: bool) -> BoardSnapshot {
    let tiles: Vec<PlacedTile> = Color::ALL
        .iter()
        .zip(Shape::ALL.iter())
        .enumerate()
        .map(|(i, (&c, &s))| PlacedTile {
            coord: Coord::new(i as i32, 0),
            tile: Tile::new(c, s),
            step_index: i,
            player_id: Some(i % 2),
        })
        .collect();
    let qwirkle_line: Vec<Coord> = (0..6).map(|x| Coord::new(x, 0)).collect();
    let cell_domains = with_domains.then(|| {
        let mask = TileMask::SAME_COLOR[0].with_empty();
        vec![
            CellDomainView {
                coord: Coord::new(0, 1),
                mask: mask.0,
                tile_candidates: mask.count_tiles(),
                allows_empty: true,
                collapsed: false,
            },
            CellDomainView {
                coord: Coord::new(1, 1),
                mask: TileMask::ALL_STATES.0,
                tile_candidates: 36,
                allows_empty: true,
                collapsed: false,
            },
        ]
    });
    BoardSnapshot {
        step_index: 6,
        bounds: Some(Bounds {
            min_x: 0,
            max_x: 5,
            min_y: 0,
            max_y: 1,
        }),
        tiles,
        anchors: vec![Coord::new(0, -1), Coord::new(2, 1)],
        highlighted: vec![Coord::new(5, 0)],
        highlight_kind: Default::default(),
        propagated: vec![Coord::new(0, 1)],
        completed_qwirkles: vec![qwirkle_line],
        cell_domains,
        metrics: Default::default(),
    }
}

#[test]
fn renders_valid_svg_and_png_with_and_without_domains() {
    let opts = RenderOptions {
        cell_size: 40,
        show_anchors: true,
        show_age_border: true,
        ..RenderOptions::default()
    };
    let dir = temp_dir("single");
    fs::create_dir_all(&dir).unwrap();

    for (name, with_dom) in [("qwirkle", false), ("wfc", true)] {
        let snap = sample_snapshot(with_dom);
        let svg = render_svg(&snap, &opts);
        assert!(svg.starts_with("<svg"));
        assert!(svg.trim_end().ends_with("</svg>"));

        let svg_path = dir.join(format!("{name}.svg"));
        let png_path = dir.join(format!("{name}.png"));
        write_svg(&svg_path, &snap, &opts).unwrap();
        write_png(&png_path, &snap, &opts).unwrap();

        let png_bytes = fs::read(&png_path).unwrap();
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        let pix = render_png_pixmap(&snap, &opts).unwrap();
        assert_eq!(pix.width(), 8 * 40);
        assert_eq!(pix.height(), 4 * 40);
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn render_trace_frames_locks_camera_and_supports_smooth_follow() {
    let snap_small = BoardSnapshot {
        step_index: 1,
        bounds: Some(Bounds::single(Coord::new(0, 0))),
        tiles: vec![PlacedTile {
            coord: Coord::new(0, 0),
            tile: Tile::new(Color::Red, Shape::Circle),
            step_index: 0,
            player_id: Some(0),
        }],
        ..BoardSnapshot::default()
    };
    let snap_large = sample_snapshot(false);
    let trace = SimulationTrace {
        format_version: SimulationTrace::FORMAT_VERSION,
        generator: "test".to_string(),
        seed: 1,
        metadata: Default::default(),
        final_bounds: snap_large.bounds,
        records: vec![
            TraceRecord {
                event: GenerationEvent::RunStarted {
                    generator: "test".to_string(),
                    seed: 1,
                    metadata: Default::default(),
                },
                snapshot: None,
            },
            TraceRecord {
                event: GenerationEvent::RunFinished {
                    total_steps: 1,
                    total_tiles_placed: 1,
                    status: RunStatus::Completed,
                    summary: Default::default(),
                },
                snapshot: Some(snap_small),
            },
            TraceRecord {
                event: GenerationEvent::RunFinished {
                    total_steps: 2,
                    total_tiles_placed: 6,
                    status: RunStatus::Completed,
                    summary: Default::default(),
                },
                snapshot: Some(snap_large),
            },
        ],
        final_snapshot: None,
    };

    let dir = temp_dir("frames");
    let count = render_trace_frames(
        &trace,
        &dir,
        FrameFormat::Png,
        RenderOptions {
            cell_size: 24,
            ..RenderOptions::default()
        },
        1,
    )
    .unwrap();
    assert_eq!(count, 2);
    let f0 = fs::read(dir.join("frame_00000.png")).unwrap();
    let f1 = fs::read(dir.join("frame_00001.png")).unwrap();
    assert_eq!(&f0[16..24], &f1[16..24]);

    let smooth_dir = temp_dir("smooth");
    let scount = render_trace_frames(
        &trace,
        &smooth_dir,
        FrameFormat::Png,
        RenderOptions {
            max_dim: Some(512),
            camera: CameraMode::SmoothFollow {
                min_span: 6,
                smoothing: 0.25,
            },
            ..RenderOptions::default()
        },
        1,
    )
    .unwrap();
    assert_eq!(scount, 2);
    let s0 = fs::read(smooth_dir.join("frame_00000.png")).unwrap();
    let s1 = fs::read(smooth_dir.join("frame_00001.png")).unwrap();
    assert_eq!(&s0[16..24], &s1[16..24]);

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&smooth_dir);
}

#[test]
fn renders_all_color_modes_wipe_compare_and_chart() {
    let snap = sample_snapshot(false);
    for mode in [
        RenderColorMode::Qwirkle,
        RenderColorMode::AgeHeatmap,
        RenderColorMode::PlayerTerritory,
        RenderColorMode::OrganicBiome,
    ] {
        let opts = RenderOptions {
            cell_size: 48,
            color_mode: mode,
            max_dim: Some(128),
            ..RenderOptions::default()
        };
        let svg = render_svg(&snap, &opts);
        assert!(svg.starts_with("<svg"));
        let pix = render_png_pixmap(&snap, &opts).unwrap();
        assert!(pix.width() <= 128 && pix.height() <= 128);
    }

    let dir = temp_dir("tools");
    let wipe_dir = dir.join("wipe");
    let wcount = render_mode_wipe_frames(
        &snap,
        &[RenderColorMode::Qwirkle, RenderColorMode::OrganicBiome],
        &wipe_dir,
        &RenderOptions {
            cell_size: 24,
            ..RenderOptions::default()
        },
        4,
        2,
    )
    .unwrap();
    assert_eq!(wcount, 8);
    assert!(wipe_dir.join("frame_00007.png").exists());

    let cmp_path = dir.join("compare.png");
    render_comparison_png(
        &[&snap, &snap],
        &cmp_path,
        &RenderOptions {
            cell_size: 24,
            ..RenderOptions::default()
        },
        12,
    )
    .unwrap();
    assert!(
        fs::read(&cmp_path)
            .unwrap()
            .starts_with(b"\x89PNG\r\n\x1a\n")
    );

    let chart_svg = render_line_chart_svg(
        "Compactness Over Time",
        "Step",
        "Compactness",
        &[
            ChartSeries {
                label: "4p".to_string(),
                points: vec![(0.0, 1.0), (10.0, 2.2), (20.0, 3.1)],
            },
            ChartSeries {
                label: "12p".to_string(),
                points: vec![(0.0, 1.0), (10.0, 2.0), (20.0, 3.3)],
            },
        ],
        Theme::Dark,
        960,
        520,
    );
    assert!(chart_svg.starts_with("<svg") && chart_svg.contains("COMPACTNESS OVER TIME"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn constrained_wfc_domain_renders_shape_symbols() {
    let mut mask = TileMask::EMPTY_ONLY;
    mask.insert_tile(Tile::new(Color::Red, Shape::Circle));
    mask.insert_tile(Tile::new(Color::Blue, Shape::Diamond));
    mask.insert_tile(Tile::new(Color::Green, Shape::Clover));

    let snap = BoardSnapshot {
        step_index: 1,
        bounds: Some(Bounds {
            min_x: 0,
            max_x: 1,
            min_y: 0,
            max_y: 0,
        }),
        tiles: Vec::new(),
        anchors: Vec::new(),
        highlighted: Vec::new(),
        highlight_kind: Default::default(),
        propagated: Vec::new(),
        completed_qwirkles: Vec::new(),
        cell_domains: Some(vec![
            CellDomainView {
                coord: Coord::new(0, 0),
                mask: mask.0,
                tile_candidates: 3,
                allows_empty: true,
                collapsed: false,
            },
            CellDomainView {
                coord: Coord::new(1, 0),
                mask: TileMask::ALL_STATES.0,
                tile_candidates: 36,
                allows_empty: true,
                collapsed: false,
            },
        ]),
        metrics: Default::default(),
    };

    let opts = RenderOptions {
        cell_size: 64,
        show_wfc_domains: true,
        ..RenderOptions::default()
    };
    let svg = render_svg(&snap, &opts);
    // Constrained cell renders vector glyphs (circle/clover circles + diamond polygon).
    assert!(svg.contains("<circle"));
    assert!(svg.contains("<polygon"));
    // Unconstrained cell still renders dimmed 6x6 pips.
    assert!(svg.contains("opacity=\"0.42\""));

    let pix = render_png_pixmap(&snap, &opts).unwrap();
    let png = pix.encode_png().unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
}

#[test]
fn transparent_bg_and_unpremultiply_rgba_work() {
    let snap = sample_snapshot(false);
    let opts = RenderOptions {
        cell_size: 40,
        padding_cells: 1,
        show_grid: false,
        show_anchors: false,
        show_highlights: false,
        transparent_bg: true,
        ..RenderOptions::default()
    };
    let svg = render_svg(&snap, &opts);
    assert!(!svg.contains(r#"<rect width="100%" height="100%""#));

    let pix = render_png_pixmap(&snap, &opts).unwrap();
    // Top-left padding corner should remain fully transparent.
    assert_eq!(pix.pixel(0, 0).unwrap().alpha(), 0);
    // Center of tile at (0, 0), shifted by padding_cells=1 -> cell (1, 1).
    let cx = 40 + 20;
    let cy = 40 + 20;
    assert_eq!(pix.pixel(cx, cy).unwrap().alpha(), 255);

    let mut raw = tiny_skia::Pixmap::new(3, 1).unwrap();
    let data = raw.data_mut();
    // pixel 0: alpha 0
    data[0..4].copy_from_slice(&[0, 0, 0, 0]);
    // pixel 1: premultiplied ~50% alpha (64, 32, 0, 128) -> straight (128, 64, 0, 128)
    data[4..8].copy_from_slice(&[64, 32, 0, 128]);
    // pixel 2: opaque (200, 100, 50, 255)
    data[8..12].copy_from_slice(&[200, 100, 50, 255]);

    let mut out = Vec::new();
    unpremultiply_rgba(&raw, &mut out);
    assert_eq!(&out[0..4], &[0, 0, 0, 0]);
    assert_eq!(&out[4..8], &[128, 64, 0, 128]);
    assert_eq!(&out[8..12], &[200, 100, 50, 255]);
}
