import init, { WasmEngine } from "./pkg/qwirkle_wasm.js";

const COLORS_DARK = ["#F03E3E", "#FF7A18", "#FFD43B", "#37B24D", "#339AF0", "#AE3EC9"];
const PLAYER_COLORS = [
  "#F03E3E", "#339AF0", "#37B24D", "#FFD43B", "#AE3EC9", "#FF7A18",
  "#22B8CF", "#E64980", "#94D82D", "#5C7CFA", "#E8590C", "#12B886",
];
const BIOME_COLORS = {
  red: "#B84A39",
  orange: "#D9913B",
  yellow: "#C7B64C",
  green: "#2B6B46",
  blue: "#1F648A",
  purple: "#6C5682",
};
const COLOR_INDEX = { red: 0, orange: 1, yellow: 2, green: 3, blue: 4, purple: 5 };
const SHAPE_NAMES = ["circle", "four_point_star", "diamond", "square", "eight_point_star", "clover"];
const HEAT_STOPS = [
  [255, 243, 191],
  [255, 212, 59],
  [247, 103, 7],
  [166, 30, 77],
  [43, 27, 61],
];

const THEMES = {
  dark: {
    bg: "#141312", sealedBg: "#0F0E0D", grid: "#26231F", tick: "#4A433A",
    tileBody: "#201E1B", bevel: "#3A352E", ink: "#090807", shadow: "#050504",
    gold: "#FFD43B", goldInner: "#FFF3BF", cyan: "#22D3EE", red: "#F03E3E", anchor: "#ACA08A",
    entLow: "#183A4A", entHigh: "#1E1C19", text: "#F4EFE2",
  },
  light: {
    bg: "#F4EFE2", sealedBg: "#E3DBC9", grid: "#D5CCB8", tick: "#8A7E66",
    tileBody: "#1E1B18", bevel: "#3D3730", ink: "#090807", shadow: "#090807",
    gold: "#FFD43B", goldInner: "#FFF3BF", cyan: "#0891B2", red: "#E03131", anchor: "#7A6E5A",
    entLow: "#BAE6FD", entHigh: "#E9E2D2", text: "#0D0C0B",
  },
};

const state = {
  ready: false,
  mode: "sim",          // "sim" | "wfc" | "trace"
  engine: null,
  loadedTrace: null,
  loadedSnapshots: [],
  loadedMetrics: [],
  cursor: 0,
  playing: false,
  accum: 0,
  lastTs: 0,
  theme: "dark",
  colorMode: "qwirkle",
  wipeEnabled: false,
  wipeModeB: "organic-biome",
  wipeFrac: 0.5,
  showAnchors: true,
  showHighlights: true,
  showDomains: true,
  autoZoom: true,
  cam: { cx: 0, cy: 0, cellSize: 44, targetCx: 0, targetCy: 0, targetCs: 44 },
  dragging: false,
  wiping: false,
  dragStart: { x: 0, y: 0, cx: 0, cy: 0 },
  hoverCell: null,
  curSnap: null,
  prevTileKeys: new Set(),
  tileBirth: new Map(),
};

const $ = (id) => document.getElementById(id);
const canvas = $("board-canvas");
const ctx = canvas.getContext("2d");

if (new URLSearchParams(window.location.search).get("embed") === "1") {
  document.body.classList.add("embed");
}

function lerpRgb(a, b, t) {
  const c = (i) => Math.round(a[i] + (b[i] - a[i]) * t);
  return `rgb(${c(0)},${c(1)},${c(2)})`;
}

function heatColor(t) {
  const s = Math.max(0, Math.min(1, t)) * (HEAT_STOPS.length - 1);
  const idx = Math.min(HEAT_STOPS.length - 2, Math.floor(s));
  return lerpRgb(HEAT_STOPS[idx], HEAT_STOPS[idx + 1], s - idx);
}

function hexToRgb(hex) {
  const v = parseInt(hex.slice(1), 16);
  return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
}

function harmoniousGlyph(hex, mode) {
  const rgb = hexToRgb(hex.startsWith("#") ? hex : "#201E1B");
  const lum = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
  const target = lum >= 145 ? [9, 8, 7] : [244, 239, 226];
  const k = lum >= 145 ? 0.78 : 0.80;
  const alpha = mode === "age-heatmap" ? 0.40 : mode === "organic-biome" ? 0.50 : 0.65;
  return { color: lerpRgb(rgb, target, k), alpha };
}

function resolveHeatGlyph(t) {
  const s = Math.max(0, Math.min(1, t)) * (HEAT_STOPS.length - 1);
  const idx = Math.min(HEAT_STOPS.length - 2, Math.floor(s));
  const f = s - idx;
  const rgb = [
    Math.round(HEAT_STOPS[idx][0] + (HEAT_STOPS[idx + 1][0] - HEAT_STOPS[idx][0]) * f),
    Math.round(HEAT_STOPS[idx][1] + (HEAT_STOPS[idx + 1][1] - HEAT_STOPS[idx][1]) * f),
    Math.round(HEAT_STOPS[idx][2] + (HEAT_STOPS[idx + 1][2] - HEAT_STOPS[idx][2]) * f),
  ];
  const lum = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
  const target = lum >= 145 ? [9, 8, 7] : [244, 239, 226];
  const k = lum >= 145 ? 0.78 : 0.80;
  return { fill: `rgb(${rgb[0]},${rgb[1]},${rgb[2]})`, glyph: lerpRgb(rgb, target, k), alpha: 0.40 };
}

function tileColors(pt, mode, pal, maxStep) {
  const cIdx = COLOR_INDEX[pt.tile.color] ?? 0;
  if (mode === "qwirkle") {
    return { fill: pal.tileBody, glyph: COLORS_DARK[cIdx], alpha: 1.0 };
  }
  if (mode === "age-heatmap") {
    const t = pt.step_index / Math.max(1, maxStep);
    return resolveHeatGlyph(t);
  }
  if (mode === "player-territory") {
    const hex = pt.player_id == null ? "#70685C" : PLAYER_COLORS[pt.player_id % PLAYER_COLORS.length];
    const g = harmoniousGlyph(hex, mode);
    return { fill: hex, glyph: g.color, alpha: g.alpha };
  }
  const hex = BIOME_COLORS[pt.tile.color] || "#2B6B46";
  const g = harmoniousGlyph(hex, mode);
  return { fill: hex, glyph: g.color, alpha: g.alpha };
}

function drawShape(shape, x, y, size, fill, alpha) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  ctx.fillStyle = fill;
  const cx = x + size * 0.5;
  const cy = y + size * 0.5;
  if (shape === "circle") {
    ctx.beginPath();
    ctx.arc(cx, cy, size * 0.31, 0, Math.PI * 2);
    ctx.fill();
  } else if (shape === "square") {
    ctx.fillRect(x + size * 0.22, y + size * 0.22, size * 0.56, size * 0.56);
  } else if (shape === "diamond") {
    ctx.beginPath();
    ctx.moveTo(cx, y + size * 0.14);
    ctx.lineTo(x + size * 0.86, cy);
    ctx.lineTo(cx, y + size * 0.86);
    ctx.lineTo(x + size * 0.14, cy);
    ctx.closePath();
    ctx.fill();
  } else if (shape === "four_point_star" || shape === "eight_point_star") {
    const pts = shape === "four_point_star" ? 4 : 8;
    const outer = shape === "four_point_star" ? 0.38 : 0.37;
    const inner = shape === "four_point_star" ? 0.14 : 0.19;
    ctx.beginPath();
    for (let i = 0; i < pts * 2; i++) {
      const a = -Math.PI / 2 + i * (Math.PI / pts);
      const r = (i % 2 === 0 ? outer : inner) * size;
      const px = cx + r * Math.cos(a);
      const py = cy + r * Math.sin(a);
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
    ctx.fill();
  } else if (shape === "clover") {
    const cr = size * 0.14;
    const off = size * 0.19;
    const lr = size * 0.145;
    for (const [ox, oy, rr] of [
      [0, 0, cr], [0, -off, lr], [off, 0, lr], [0, off, lr], [-off, 0, lr],
    ]) {
      ctx.beginPath();
      ctx.arc(cx + ox, cy + oy, rr, 0, Math.PI * 2);
      ctx.fill();
    }
  }
  ctx.restore();
}

function resizeCanvas() {
  const wrap = $("canvas-wrap");
  const dpr = window.devicePixelRatio || 1;
  const w = wrap.clientWidth;
  const h = wrap.clientHeight;
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  return { w, h };
}

function computeTargetCamera(snap) {
  const wrap = $("canvas-wrap");
  const w = wrap.clientWidth || 800;
  const h = wrap.clientHeight || 560;
  const b = snap?.bounds || { min_x: -4, max_x: 4, min_y: -4, max_y: 4 };
  const pad = 1.5;
  const bw = b.max_x - b.min_x + 1 + pad * 2;
  const bh = b.max_y - b.min_y + 1 + pad * 2;
  state.cam.targetCx = (b.min_x + b.max_x + 1) * 0.5;
  state.cam.targetCy = (b.min_y + b.max_y + 1) * 0.5;
  state.cam.targetCs = Math.max(4, Math.min(64, Math.min(w / bw, h / bh)));
}

function snapCameraImmediate() {
  computeTargetCamera(state.curSnap);
  state.cam.cx = state.cam.targetCx;
  state.cam.cy = state.cam.targetCy;
  state.cam.cellSize = state.cam.targetCs;
}

function renderPass(snap, mode, w, h, now) {
  const pal = THEMES[state.theme];
  ctx.fillStyle = pal.bg;
  ctx.fillRect(0, 0, w, h);

  const cs = state.cam.cellSize;
  const toScreen = (gx, gy) => [
    w * 0.5 + (gx - state.cam.cx) * cs,
    h * 0.5 + (gy - state.cam.cy) * cs,
  ];
  const minGx = Math.floor(state.cam.cx - w / (2 * cs)) - 1;
  const maxGx = Math.ceil(state.cam.cx + w / (2 * cs)) + 1;
  const minGy = Math.floor(state.cam.cy - h / (2 * cs)) - 1;
  const maxGy = Math.ceil(state.cam.cy + h / (2 * cs)) + 1;

  // Crosshair tactical grid.
  if (cs >= 14) {
    ctx.strokeStyle = pal.grid;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let x = minGx; x <= maxGx; x++) {
      const [sx] = toScreen(x, 0);
      ctx.moveTo(sx, 0);
      ctx.lineTo(sx, h);
    }
    for (let y = minGy; y <= maxGy; y++) {
      const [, sy] = toScreen(0, y);
      ctx.moveTo(0, sy);
      ctx.lineTo(w, sy);
    }
    ctx.stroke();

    const tick = Math.min(3, cs * 0.12);
    ctx.strokeStyle = pal.tick;
    ctx.beginPath();
    for (let y = minGy; y <= maxGy; y++) {
      const [, sy] = toScreen(0, y);
      for (let x = minGx; x <= maxGx; x++) {
        const [sx] = toScreen(x, 0);
        ctx.moveTo(sx - tick, sy);
        ctx.lineTo(sx + tick, sy);
        ctx.moveTo(sx, sy - tick);
        ctx.lineTo(sx, sy + tick);
      }
    }
    ctx.stroke();
  }

  if (!snap) return;

  // WFC domains: recessed `x` cells for sealed-empty, dimmed 36-pip unconstrained cells,
  // and full-bright constrained neighbor cells (neutral ink border; cyan reserved for pruned).
  if (state.showDomains && snap.cell_domains && cs >= 12) {
    for (const dom of snap.cell_domains) {
      if (dom.coord.x < minGx || dom.coord.x > maxGx || dom.coord.y < minGy || dom.coord.y > maxGy) continue;
      const [ox, oy] = toScreen(dom.coord.x, dom.coord.y);
      if (dom.collapsed) {
        if (dom.tile_candidates === 0 && cs >= 14) {
          ctx.fillStyle = pal.sealedBg;
          ctx.fillRect(ox + 1.5, oy + 1.5, cs - 3, cs - 3);
          ctx.strokeStyle = pal.grid;
          ctx.lineWidth = 1;
          ctx.strokeRect(ox + 1.5, oy + 1.5, cs - 3, cs - 3);
          const inset = cs * 0.28;
          ctx.strokeStyle = pal.tick;
          ctx.lineWidth = 1.4;
          ctx.beginPath();
          ctx.moveTo(ox + inset, oy + inset);
          ctx.lineTo(ox + cs - inset, oy + cs - inset);
          ctx.moveTo(ox + cs - inset, oy + inset);
          ctx.lineTo(ox + inset, oy + cs - inset);
          ctx.stroke();
        }
        continue;
      }
      const constrained = dom.tile_candidates < 36;
      ctx.fillStyle = constrained ? pal.entLow : pal.entHigh;
      ctx.fillRect(ox + 1.5, oy + 1.5, cs - 3, cs - 3);
      ctx.strokeStyle = pal.ink;
      ctx.lineWidth = 1.5;
      ctx.strokeRect(ox + 1.5, oy + 1.5, cs - 3, cs - 3);

      const inset = cs * 0.14;
      const step = (cs - inset * 2) / 6;
      const pip = Math.max(1.2, step * 0.68);
      const po = (step - pip) * 0.5;
      const mask = BigInt(dom.mask);
      ctx.save();
      ctx.globalAlpha = constrained ? 1.0 : 0.42;
      for (let i = 0; i < 36; i++) {
        if ((mask & (1n << BigInt(i))) !== 0n) {
          const c = Math.floor(i / 6);
          const s = i % 6;
          ctx.fillStyle = COLORS_DARK[c];
          ctx.fillRect(ox + inset + s * step + po, oy + inset + c * step + po, pip, pip);
        }
      }
      ctx.restore();
    }
  }

  // Sharp diamond anchors.
  if (state.showAnchors && snap.anchors && cs >= 10) {
    const r = Math.max(2, cs * 0.13);
    for (const a of snap.anchors) {
      const [ox, oy] = toScreen(a.x, a.y);
      const cx = ox + cs * 0.5;
      const cy = oy + cs * 0.5;
      ctx.fillStyle = pal.anchor;
      ctx.beginPath();
      ctx.moveTo(cx, cy - r);
      ctx.lineTo(cx + r, cy);
      ctx.lineTo(cx, cy + r);
      ctx.lineTo(cx - r, cy);
      ctx.closePath();
      ctx.fill();
      if (cs >= 16) {
        ctx.strokeStyle = pal.ink;
        ctx.lineWidth = 1.3;
        ctx.stroke();
      }
    }
  }

  // Tiles with hard shadows, chisel bevels, and subtle pop-in.
  let maxStep = 1;
  for (const t of snap.tiles) if (t.step_index > maxStep) maxStep = t.step_index;

  for (const pt of snap.tiles) {
    if (pt.coord.x < minGx || pt.coord.x > maxGx || pt.coord.y < minGy || pt.coord.y > maxGy) continue;
    const key = `${pt.coord.x},${pt.coord.y}`;
    const born = state.tileBirth.get(key);
    let pop = 1.0;
    if (born != null) {
      const age = (now - born) / 140;
      if (age < 1.0) pop = 0.72 + 0.28 * (1 - Math.pow(1 - age, 3));
    }
    const [ox, oy] = toScreen(pt.coord.x, pt.coord.y);
    const pad = cs < 12 ? cs * 0.03 : cs * 0.08;
    const fullSize = Math.max(1, cs - pad * 2);
    const size = fullSize * pop;
    const tx = ox + pad + (fullSize - size) * 0.5;
    const ty = oy + pad + (fullSize - size) * 0.5;
    const tc = tileColors(pt, mode, pal, maxStep);

    if (cs >= 14) {
      const sh = Math.max(2, Math.min(5, cs * 0.08));
      ctx.fillStyle = pal.shadow;
      ctx.fillRect(tx + sh, ty + sh, size, size);
    }

    ctx.fillStyle = tc.fill;
    ctx.fillRect(tx, ty, size, size);
    ctx.strokeStyle = pal.ink;
    ctx.lineWidth = cs < 12 ? 0.6 : Math.max(1.5, Math.min(3.0, cs * 0.06));
    ctx.strokeRect(tx, ty, size, size);

    if (cs >= 14) {
      ctx.strokeStyle = mode === "qwirkle" ? pal.bevel : "rgba(244,239,226,0.28)";
      ctx.lineWidth = Math.max(1, Math.min(2, cs * 0.032));
      const ins = Math.max(1.8, cs * 0.055);
      ctx.beginPath();
      ctx.moveTo(tx + ins, ty + size - ins);
      ctx.lineTo(tx + ins, ty + ins);
      ctx.lineTo(tx + size - ins, ty + ins);
      ctx.stroke();
    }

    if (mode === "qwirkle" && cs >= 18) {
      const rel = Math.max(1.2, Math.min(2.2, cs * 0.03));
      drawShape(pt.tile.shape, tx + rel, ty + rel, size, pal.ink, 0.85);
    }
    drawShape(pt.tile.shape, tx, ty, size, tc.glyph, tc.alpha);
  }

  // Completed 6-tile Qwirkle celebration frames.
  if (state.showHighlights && snap.completed_qwirkles) {
    for (const line of snap.completed_qwirkles) {
      if (!line.length) continue;
      let lx0 = line[0].x, lx1 = line[0].x, ly0 = line[0].y, ly1 = line[0].y;
      for (const c of line) {
        lx0 = Math.min(lx0, c.x); lx1 = Math.max(lx1, c.x);
        ly0 = Math.min(ly0, c.y); ly1 = Math.max(ly1, c.y);
      }
      const [ox, oy] = toScreen(lx0, ly0);
      const pw = (lx1 - lx0 + 1) * cs - cs * 0.04;
      const ph = (ly1 - ly0 + 1) * cs - cs * 0.04;
      ctx.strokeStyle = pal.ink; ctx.lineWidth = Math.max(4, cs * 0.16);
      ctx.strokeRect(ox + cs * 0.02, oy + cs * 0.02, pw, ph);
      ctx.strokeStyle = pal.gold; ctx.lineWidth = Math.max(2.6, cs * 0.10);
      ctx.strokeRect(ox + cs * 0.02, oy + cs * 0.02, pw, ph);
      ctx.strokeStyle = pal.goldInner; ctx.lineWidth = Math.max(1.1, cs * 0.04);
      ctx.strokeRect(ox + cs * 0.02, oy + cs * 0.02, pw, ph);
    }
  }

  // Cyan propagation cursors & semantic active-step cursor.
  if (state.showHighlights && snap.propagated) {
    const sw = Math.max(1.6, Math.min(3.0, cs * 0.065));
    for (const p of snap.propagated) {
      const [ox, oy] = toScreen(p.x, p.y);
      const pad = cs * 0.04;
      ctx.strokeStyle = pal.ink; ctx.lineWidth = sw + 2;
      ctx.strokeRect(ox + pad, oy + pad, cs - pad * 2, cs - pad * 2);
      ctx.strokeStyle = pal.cyan; ctx.lineWidth = sw;
      ctx.strokeRect(ox + pad, oy + pad, cs - pad * 2, cs - pad * 2);
    }
  }
  if (state.showHighlights && snap.highlighted) {
    const hiColor = snap.highlight_kind === "sealed_empty"
      ? pal.anchor
      : snap.highlight_kind === "contradiction"
        ? pal.red
        : pal.gold;
    const sw = Math.max(2.0, Math.min(4.0, cs * 0.08));
    for (const hCell of snap.highlighted) {
      const [ox, oy] = toScreen(hCell.x, hCell.y);
      const pad = cs * 0.025;
      ctx.strokeStyle = pal.ink; ctx.lineWidth = sw + 2;
      ctx.strokeRect(ox + pad, oy + pad, cs - pad * 2, cs - pad * 2);
      ctx.strokeStyle = hiColor; ctx.lineWidth = sw;
      ctx.strokeRect(ox + pad, oy + pad, cs - pad * 2, cs - pad * 2);
    }
  }
}

function renderFrame(now) {
  const { w, h } = resizeCanvas();
  if (state.autoZoom && !state.dragging) {
    state.cam.cx += (state.cam.targetCx - state.cam.cx) * 0.14;
    state.cam.cy += (state.cam.targetCy - state.cam.cy) * 0.14;
    state.cam.cellSize += (state.cam.targetCs - state.cam.cellSize) * 0.14;
  }

  if (state.wipeEnabled && state.curSnap) {
    const splitX = Math.round(w * state.wipeFrac);
    ctx.save();
    ctx.beginPath(); ctx.rect(0, 0, splitX, h); ctx.clip();
    renderPass(state.curSnap, state.colorMode, w, h, now);
    ctx.restore();
    ctx.save();
    ctx.beginPath(); ctx.rect(splitX, 0, w - splitX, h); ctx.clip();
    renderPass(state.curSnap, state.wipeModeB, w, h, now);
    ctx.restore();
    $("wipe-handle").style.left = `${state.wipeFrac * 100}%`;
  } else {
    renderPass(state.curSnap, state.colorMode, w, h, now);
  }
  updateInspector();
}

function totalSteps() {
  if (state.mode === "trace") return state.loadedSnapshots.length;
  return state.engine ? state.engine.len() : 0;
}

function loadCursor(idx) {
  const total = totalSteps();
  if (!total) return;
  const clamped = Math.max(0, Math.min(total - 1, idx));
  state.cursor = clamped;
  let snap;
  if (state.mode === "trace") {
    snap = state.loadedSnapshots[clamped];
  } else {
    snap = JSON.parse(state.engine.snapshot_at(clamped));
  }
  const now = performance.now();
  const nextKeys = new Set();
  for (const pt of snap.tiles) {
    const k = `${pt.coord.x},${pt.coord.y}`;
    nextKeys.add(k);
    if (!state.prevTileKeys.has(k)) state.tileBirth.set(k, now);
  }
  state.prevTileKeys = nextKeys;
  state.curSnap = snap;
  if (state.autoZoom && !state.dragging) computeTargetCamera(snap);

  $("timeline").max = Math.max(0, total - 1);
  $("timeline").value = clamped;
  $("step-readout").textContent = `STEP ${clamped} / ${Math.max(0, total - 1)}`;
  updateStepFeed(clamped);
  updateTelemetry();
}

function updateStepFeed(idx) {
  const el = $("step-feed");
  let ev = null;
  if (state.mode === "trace") {
    const rec = state.loadedTrace?.records?.[idx];
    ev = rec?.event || null;
  } else if (state.engine) {
    try { ev = JSON.parse(state.engine.event_at(idx)); } catch { ev = null; }
  }
  if (!ev) {
    el.textContent = "READY";
    return;
  }
  if (ev.kind === "run_started") {
    el.textContent = `START · ${ev.generator.toUpperCase()} SEED ${ev.seed}`;
  } else if (ev.kind === "qwirkle_turn") {
    const p = ev.player_id + 1;
    if (ev.action?.type === "place") {
      const q = ev.qwirkles_scored ? ` · ${ev.qwirkles_scored} QWIRKLE!` : "";
      el.textContent = `TURN ${ev.turn_index} · P${p} PLACED ${ev.action.placements.length} (+${ev.score_gained} PTS)${q}`;
    } else if (ev.action?.type === "swap") {
      el.textContent = `TURN ${ev.turn_index} · P${p} SWAPPED ${ev.action.count}`;
    } else {
      el.textContent = `TURN ${ev.turn_index} · P${p} PASSED`;
    }
  } else if (ev.kind === "wfc_step") {
    const c = `(${ev.coord.x},${ev.coord.y})`;
    if (ev.outcome?.type === "collapsed_tile") {
      const t = ev.outcome.tile;
      el.textContent = `STEP ${ev.step_index} · PLACED ${c} ${t.color.toUpperCase()} ${t.shape.toUpperCase()} · PRUNED ${ev.propagated_cells}`;
    } else if (ev.outcome?.type === "collapsed_empty") {
      el.textContent = `STEP ${ev.step_index} · SEALED ${c} EMPTY`;
    } else if (ev.outcome?.type === "contradiction") {
      el.textContent = `STEP ${ev.step_index} · ${ev.outcome.restarted ? "RESTARTED" : "BACKTRACK"} @ ${c}`;
    }
  } else {
    el.textContent = `FINISHED · ${ev.total_tiles_placed ?? 0} TILES`;
  }
}

function drawSparkline(svgId, values, color) {
  const svg = $(svgId);
  const w = 220, h = 48, pad = 4;
  if (!values.length) {
    svg.innerHTML = "";
    return;
  }
  let min = 0, max = Math.max(...values, 1);
  const pts = values.map((v, i) => {
    const x = values.length === 1 ? w : pad + (i / (values.length - 1)) * (w - pad * 2);
    const y = h - pad - ((v - min) / (max - min)) * (h - pad * 2);
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  }).join(" ");
  const pal = THEMES[state.theme];
  svg.innerHTML = `<polyline points="${pts}" fill="none" stroke="${pal.ink}" stroke-width="4.5" stroke-linejoin="miter"/>` +
    `<polyline points="${pts}" fill="none" stroke="${color}" stroke-width="2.5" stroke-linejoin="miter"/>`;
}

function updateTelemetry() {
  const series = state.mode === "trace"
    ? state.loadedMetrics
    : state.engine ? JSON.parse(state.engine.metrics_series_json()) : [];
  const slice = series.slice(0, state.cursor + 1);
  const last = slice[slice.length - 1] || { tiles: 0, qwirkles: 0, compactness: 0, anchors: 0, entropy: 0 };
  const pal = THEMES[state.theme];
  $("stat-tiles").textContent = last.tiles;
  $("stat-qwirkles").textContent = last.qwirkles;
  $("stat-compact").textContent = (last.compactness || 0).toFixed(2);
  const isWfc = state.mode === "wfc" || (state.mode === "trace" && state.loadedTrace?.generator === "qwirkle_wfc");
  $("stat-extra-label").textContent = isWfc ? "ENTROPY" : "FRONTIER";
  $("stat-extra").textContent = isWfc ? (last.entropy || 0).toFixed(2) : (last.anchors || 0);

  drawSparkline("spark-tiles", slice.map((p) => p.tiles), pal.gold);
  drawSparkline("spark-qwirkles", slice.map((p) => p.qwirkles), "#37B24D");
  drawSparkline("spark-compact", slice.map((p) => p.compactness || 0), pal.cyan);
  drawSparkline("spark-extra", slice.map((p) => isWfc ? (p.entropy || 0) : (p.anchors || 0)), "#FF7A18");
}

function updateInspector() {
  const card = $("inspector-card");
  if (!state.hoverCell || !state.curSnap) {
    card.classList.add("hidden");
    return;
  }
  const { x, y } = state.hoverCell;
  const tile = state.curSnap.tiles.find((t) => t.coord.x === x && t.coord.y === y);
  if (tile) {
    card.classList.remove("hidden");
    const playerLine = tile.player_id == null ? "WFC CELL" : `PLAYER #${tile.player_id + 1}`;
    card.innerHTML =
      `<div class="ins-title">(${x}, ${y}) // TILE</div>` +
      `<div>COLOR: ${tile.tile.color.toUpperCase()}</div>` +
      `<div>SHAPE: ${tile.tile.shape.toUpperCase()}</div>` +
      `<div>STEP: #${tile.step_index}</div>` +
      `<div>${playerLine}</div>`;
    return;
  }
  const dom = state.curSnap.cell_domains?.find((d) => d.coord.x === x && d.coord.y === y);
  if (dom && dom.collapsed && dom.tile_candidates === 0) {
    card.classList.remove("hidden");
    card.innerHTML =
      `<div class="ins-title">(${x}, ${y}) // SEALED EMPTY</div>` +
      `<div>Collapsed to Empty.</div>` +
      `<div>Terminates adjacent lines.</div>`;
    return;
  }
  if (dom && !dom.collapsed) {
    card.classList.remove("hidden");
    const mask = BigInt(dom.mask);
    let cells = "";
    for (let i = 0; i < 36; i++) {
      const on = (mask & (1n << BigInt(i))) !== 0n;
      const col = on ? COLORS_DARK[Math.floor(i / 6)] : "transparent";
      cells += `<div style="background:${col};opacity:${on ? 1 : 0.18}"></div>`;
    }
    card.innerHTML =
      `<div class="ins-title">(${x}, ${y}) // SUPERPOSITION</div>` +
      `<div>LEGAL TILES: ${dom.tile_candidates} / 36</div>` +
      `<div>EMPTY OK: ${dom.allows_empty ? "YES" : "NO"}</div>` +
      `<div class="domain-mini">${cells}</div>`;
    return;
  }
  card.classList.add("hidden");
}

function forgeSim() {
  if (!state.ready) return;
  state.playing = false;
  $("btn-play").textContent = "PLAY";
  state.mode = "sim";
  state.prevTileKeys.clear();
  state.tileBirth.clear();
  const players = parseInt($("sim-players").value, 10);
  const stones = parseInt($("sim-stones").value, 10);
  const seed = BigInt($("sim-seed").value || "42");
  const swap = parseInt($("sim-swap").value, 10);
  const avoid5 = $("sim-tiebreak").value === "avoid5";
  state.engine = WasmEngine.new_sim(players, seed, stones, swap, avoid5);
  state.engine.step_many(1);
  loadCursor(state.engine.len() - 1);
  snapCameraImmediate();
  $("status-badge").textContent = `SOLVER // ${players}P SEED ${seed}`;
}

function forgeWfc() {
  if (!state.ready) return;
  state.playing = false;
  $("btn-play").textContent = "PLAY";
  state.mode = "wfc";
  state.prevTileKeys.clear();
  state.tileBirth.clear();
  const sz = parseInt($("wfc-size").value, 10);
  const frontier = $("wfc-mode").value === "frontier";
  const affinity = $("wfc-guide").value === "affinity";
  const ew = parseFloat($("wfc-empty").value);
  const lb = parseFloat($("wfc-bonus").value);
  const seed = BigInt($("wfc-seed").value || "42");
  const stopF = $("wfc-stop-frontier").checked;
  state.engine = WasmEngine.new_wfc(sz, sz, seed, ew, frontier, affinity, lb, stopF);
  state.engine.step_many(1);
  loadCursor(state.engine.len() - 1);
  snapCameraImmediate();
  $("status-badge").textContent = `WFC // ${sz}x${sz} ${affinity ? "AFFINITY" : "UNIFORM"}`;
}

function replayLoadedTrace(trace) {
  state.playing = false;
  $("btn-play").textContent = "PLAY";
  state.mode = "trace";
  state.loadedTrace = trace;
  state.loadedSnapshots = [];
  state.loadedMetrics = [];

  const bounds = trace.final_bounds || trace.final_snapshot?.bounds || { min_x: 0, max_x: 10, min_y: 0, max_y: 10 };
  if (trace.generator === "qwirkle_wfc") {
    const w = bounds.max_x - bounds.min_x + 1;
    const h = bounds.max_y - bounds.min_y + 1;
    const ALL = (1n << 37n) - 1n;
    const EMPTY = 1n << 36n;
    const grid = new Array(w * h).fill(ALL);
    let stepTiles = new Map();
    let stepIdx = 0;
    const pushSnap = (highlighted, highlightKind, propagated, qwirkles, entropy) => {
      const tiles = Array.from(stepTiles.values());
      const doms = [];
      for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
          const m = grid[y * w + x];
          let tc = 0;
          for (let i = 0; i < 36; i++) if ((m & (1n << BigInt(i))) !== 0n) tc++;
          const collapsed = (m & (m - 1n)) === 0n;
          doms.push({ coord: { x, y }, mask: m.toString(), tile_candidates: tc, allows_empty: (m & EMPTY) !== 0n, collapsed });
        }
      }
      state.loadedSnapshots.push({
        step_index: stepIdx, bounds, tiles, anchors: [], highlighted, highlight_kind: highlightKind, propagated, completed_qwirkles: qwirkles, cell_domains: doms,
        metrics: { tile_count: tiles.length, qwirkle_count: 0, compactness: 0 },
      });
      state.loadedMetrics.push({ step: stepIdx, tiles: tiles.length, qwirkles: 0, compactness: 0, anchors: 0, entropy });
    };
    pushSnap([], "tile_placed", [], [], 0);
    for (const rec of trace.records) {
      const ev = rec.event;
      if (ev.kind === "wfc_step") {
        stepIdx++;
        let hKind = "tile_placed";
        if (ev.outcome?.type === "collapsed_empty") hKind = "sealed_empty";
        else if (ev.outcome?.type === "contradiction") hKind = "contradiction";
        if (ev.outcome?.type === "contradiction" && ev.outcome.restarted) {
          grid.fill(ALL); stepTiles.clear();
        } else if (ev.domain_deltas) {
          for (const d of ev.domain_deltas) {
            const idx = (d.coord.y - bounds.min_y) * w + (d.coord.x - bounds.min_x);
            grid[idx] = BigInt(d.after_mask);
            const m = grid[idx];
            const key = `${d.coord.x},${d.coord.y}`;
            if ((m & (m - 1n)) === 0n && m !== EMPTY && m !== 0n) {
              let ti = 0;
              for (let b = 0; b < 36; b++) if (m === (1n << BigInt(b))) { ti = b; break; }
              const color = Object.keys(COLOR_INDEX)[Math.floor(ti / 6)];
              const shape = SHAPE_NAMES[ti % 6];
              stepTiles.set(key, { coord: d.coord, tile: { color, shape }, step_index: ev.step_index, player_id: null });
            } else {
              stepTiles.delete(key);
            }
          }
        }
        const prop = (ev.domain_deltas || []).filter((d) => d.coord.x !== ev.coord.x || d.coord.y !== ev.coord.y).map((d) => d.coord);
        pushSnap([ev.coord], hKind, prop, ev.completed_qwirkles || [], ev.entropy_before || 0);
      }
    }
    if (trace.final_snapshot) {
      state.loadedSnapshots[state.loadedSnapshots.length - 1] = trace.final_snapshot;
      state.loadedMetrics[state.loadedMetrics.length - 1].compactness = trace.final_snapshot.metrics.compactness;
      state.loadedMetrics[state.loadedMetrics.length - 1].qwirkles = trace.final_snapshot.metrics.qwirkle_count;
    }
  } else {
    const tiles = [];
    let qCount = 0;
    let b = null;
    state.loadedSnapshots.push({ step_index: 0, bounds, tiles: [], anchors: [], highlighted: [], completed_qwirkles: [], metrics: { tile_count: 0, qwirkle_count: 0, compactness: 0 } });
    state.loadedMetrics.push({ step: 0, tiles: 0, qwirkles: 0, compactness: 0, anchors: 0, entropy: 0 });
    for (const rec of trace.records) {
      const ev = rec.event;
      if (ev.kind === "qwirkle_turn") {
        let hi = [];
        if (ev.action?.type === "place") {
          for (const pt of ev.action.placements) {
            tiles.push(pt);
            hi.push(pt.coord);
            b = b ? {
              min_x: Math.min(b.min_x, pt.coord.x), max_x: Math.max(b.max_x, pt.coord.x),
              min_y: Math.min(b.min_y, pt.coord.y), max_y: Math.max(b.max_y, pt.coord.y),
            } : { min_x: pt.coord.x, max_x: pt.coord.x, min_y: pt.coord.y, max_y: pt.coord.y };
          }
        }
        qCount += ev.qwirkles_scored || 0;
        const cq = (ev.scored_lines || []).filter((l) => l.is_qwirkle).map((l) => l.coords);
        state.loadedSnapshots.push({
          step_index: ev.turn_index + 1, bounds: b || bounds, tiles: tiles.slice(), anchors: [],
          highlighted: hi, completed_qwirkles: cq,
          metrics: { tile_count: tiles.length, qwirkle_count: qCount, compactness: rec.snapshot?.metrics?.compactness || 0 },
        });
        state.loadedMetrics.push({
          step: ev.turn_index + 1, tiles: tiles.length, qwirkles: qCount,
          compactness: rec.snapshot?.metrics?.compactness || 0, anchors: ev.anchor_count || 0, entropy: 0,
        });
      }
    }
    if (trace.final_snapshot && state.loadedSnapshots.length) {
      state.loadedSnapshots[state.loadedSnapshots.length - 1] = trace.final_snapshot;
    }
  }
  loadCursor(state.loadedSnapshots.length - 1);
  snapCameraImmediate();
  $("status-badge").textContent = `TRACE // ${trace.generator} v${trace.format_version}`;
}

function downloadBlob(content, filename, type) {
  const blob = content instanceof Blob ? content : new Blob([content], { type });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url; a.download = filename; a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function wireEvents() {
  document.querySelectorAll(".tab").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll(".tab").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      const m = btn.dataset.mode;
      $("params-sim").classList.toggle("hidden", m !== "sim");
      $("params-wfc").classList.toggle("hidden", m !== "wfc");
      $("params-trace").classList.toggle("hidden", m !== "trace");
      if (m === "sim") forgeSim();
      if (m === "wfc") forgeWfc();
    });
  });

  $("theme-toggle").addEventListener("click", () => {
    state.theme = state.theme === "dark" ? "light" : "dark";
    document.documentElement.dataset.theme = state.theme;
    $("theme-toggle").textContent = state.theme === "dark" ? "LIGHT PAPER" : "DARK SLATE";
    updateTelemetry();
  });

  const bindVal = (id, outId, fmt = (v) => v) => {
    $(id).addEventListener("input", () => { $(outId).textContent = fmt($(id).value); });
  };
  bindVal("sim-players", "sim-players-val");
  bindVal("sim-stones", "sim-stones-val");
  bindVal("sim-swap", "sim-swap-val");
  bindVal("wfc-size", "wfc-size-val", (v) => `${v}\u00d7${v}`);
  bindVal("wfc-empty", "wfc-empty-val");
  bindVal("wfc-bonus", "wfc-bonus-val");

  $("sim-rand-seed").addEventListener("click", () => { $("sim-seed").value = Math.floor(Math.random() * 100000); forgeSim(); });
  $("wfc-rand-seed").addEventListener("click", () => { $("wfc-seed").value = Math.floor(Math.random() * 100000); forgeWfc(); });
  $("btn-gen-sim").addEventListener("click", forgeSim);
  $("btn-gen-wfc").addEventListener("click", forgeWfc);

  document.querySelectorAll(".chip").forEach((c) => {
    c.addEventListener("click", () => {
      document.querySelectorAll(".chip").forEach((x) => x.classList.remove("active"));
      c.classList.add("active");
      state.colorMode = c.dataset.cm;
    });
  });

  $("wipe-enable").addEventListener("change", (e) => {
    state.wipeEnabled = e.target.checked;
    $("wipe-controls").classList.toggle("hidden", !state.wipeEnabled);
    $("wipe-handle").classList.toggle("hidden", !state.wipeEnabled);
  });
  $("wipe-mode-b").addEventListener("change", (e) => { state.wipeModeB = e.target.value; });
  $("ov-anchors").addEventListener("change", (e) => { state.showAnchors = e.target.checked; });
  $("ov-highlights").addEventListener("change", (e) => { state.showHighlights = e.target.checked; });
  $("ov-domains").addEventListener("change", (e) => { state.showDomains = e.target.checked; });
  $("ov-autozoom").addEventListener("change", (e) => { state.autoZoom = e.target.checked; });

  $("btn-fit").addEventListener("click", snapCameraImmediate);
  $("btn-reset").addEventListener("click", () => { state.playing = false; $("btn-play").textContent = "PLAY"; loadCursor(0); });
  $("btn-prev").addEventListener("click", () => { state.playing = false; $("btn-play").textContent = "PLAY"; loadCursor(state.cursor - 1); });
  $("btn-next").addEventListener("click", () => {
    if (state.mode !== "trace" && state.engine && state.cursor >= state.engine.len() - 1) state.engine.step();
    loadCursor(state.cursor + 1);
  });
  $("btn-end").addEventListener("click", () => {
    state.playing = false;
    $("btn-play").textContent = "PLAY";
    if (state.mode !== "trace" && state.engine) {
      while (!state.engine.is_finished()) state.engine.step_many(64);
    }
    loadCursor(totalSteps() - 1);
    snapCameraImmediate();
  });
  $("btn-play").addEventListener("click", () => {
    state.playing = !state.playing;
    $("btn-play").textContent = state.playing ? "PAUSE" : "PLAY";
  });
  $("timeline").addEventListener("input", (e) => {
    state.playing = false;
    $("btn-play").textContent = "PLAY";
    loadCursor(parseInt(e.target.value, 10));
  });

  // Exports.
  $("btn-export-png").addEventListener("click", () => {
    canvas.toBlob((blob) => { if (blob) downloadBlob(blob, `qwirkle_${state.mode}_${state.cursor}.png`, "image/png"); });
  });
  $("btn-export-svg").addEventListener("click", () => {
    if (state.engine && state.mode !== "trace") {
      const svg = state.engine.export_svg(state.cursor, state.colorMode, state.theme, state.showAnchors, state.showDomains);
      downloadBlob(svg, `qwirkle_${state.mode}_${state.cursor}.svg`, "image/svg+xml");
    }
  });
  $("btn-export-json").addEventListener("click", () => {
    if (state.engine && state.mode !== "trace") {
      downloadBlob(state.engine.export_trace_json(), `qwirkle_${state.mode}_trace_v2.json`, "application/json");
    } else if (state.loadedTrace) {
      downloadBlob(JSON.stringify(state.loadedTrace, null, 2), "qwirkle_trace_v2.json", "application/json");
    }
  });

  // Drag & drop trace JSON.
  const dz = $("drop-zone");
  const handleFile = async (file) => {
    if (!file) return;
    try {
      const trace = JSON.parse(await file.text());
      replayLoadedTrace(trace);
    } catch (err) {
      $("status-badge").textContent = `ERR: ${err.message}`;
    }
  };
  $("trace-file").addEventListener("change", (e) => handleFile(e.target.files[0]));
  dz.addEventListener("dragover", (e) => { e.preventDefault(); dz.classList.add("dragover"); });
  dz.addEventListener("dragleave", () => dz.classList.remove("dragover"));
  dz.addEventListener("drop", (e) => { e.preventDefault(); dz.classList.remove("dragover"); handleFile(e.dataTransfer.files[0]); });

  // Canvas pan/zoom + hover inspector + wipe handle.
  const wrap = $("canvas-wrap");
  $("wipe-handle").addEventListener("pointerdown", (e) => {
    e.stopPropagation();
    state.wiping = true;
    $("wipe-handle").setPointerCapture(e.pointerId);
  });
  wrap.addEventListener("pointerdown", (e) => {
    state.dragging = true;
    state.dragStart = { x: e.clientX, y: e.clientY, cx: state.cam.cx, cy: state.cam.cy };
    wrap.setPointerCapture(e.pointerId);
  });
  wrap.addEventListener("pointermove", (e) => {
    const rect = canvas.getBoundingClientRect();
    if (state.wiping) {
      state.wipeFrac = Math.max(0.05, Math.min(0.95, (e.clientX - rect.left) / rect.width));
      return;
    }
    if (state.dragging) {
      state.autoZoom = false;
      $("ov-autozoom").checked = false;
      state.cam.cx = state.dragStart.cx - (e.clientX - state.dragStart.x) / state.cam.cellSize;
      state.cam.cy = state.dragStart.cy - (e.clientY - state.dragStart.y) / state.cam.cellSize;
      state.cam.targetCx = state.cam.cx;
      state.cam.targetCy = state.cam.cy;
      return;
    }
    const gx = Math.floor(state.cam.cx + (e.clientX - rect.left - rect.width * 0.5) / state.cam.cellSize);
    const gy = Math.floor(state.cam.cy + (e.clientY - rect.top - rect.height * 0.5) / state.cam.cellSize);
    state.hoverCell = { x: gx, y: gy };
  });
  wrap.addEventListener("pointerup", () => { state.dragging = false; state.wiping = false; });
  wrap.addEventListener("pointerleave", () => { state.hoverCell = null; });
  wrap.addEventListener("wheel", (e) => {
    e.preventDefault();
    state.autoZoom = false;
    $("ov-autozoom").checked = false;
    const factor = e.deltaY < 0 ? 1.12 : 0.89;
    state.cam.cellSize = Math.max(4, Math.min(96, state.cam.cellSize * factor));
    state.cam.targetCs = state.cam.cellSize;
  }, { passive: false });
}

function tick(ts) {
  const dt = state.lastTs ? Math.min(0.1, (ts - state.lastTs) / 1000) : 0;
  state.lastTs = ts;
  if (state.playing) {
    const rate = parseInt($("speed").value, 10);
    state.accum += dt * rate;
    const steps = Math.floor(state.accum);
    if (steps >= 1) {
      state.accum -= steps;
      if (state.mode === "trace") {
        if (state.cursor + 1 >= state.loadedSnapshots.length) {
          state.playing = false;
          $("btn-play").textContent = "PLAY";
        } else {
          loadCursor(state.cursor + steps);
        }
      } else if (state.engine) {
        if (state.cursor + 1 < state.engine.len()) {
          loadCursor(state.cursor + steps);
        } else if (!state.engine.is_finished()) {
          state.engine.step_many(steps);
          loadCursor(state.engine.len() - 1);
        } else {
          state.playing = false;
          $("btn-play").textContent = "PLAY";
        }
      }
    }
  }
  renderFrame(ts);
  requestAnimationFrame(tick);
}

async function boot() {
  wireEvents();
  window.addEventListener("keydown", (e) => {
    if (["INPUT", "SELECT", "TEXTAREA"].includes(document.activeElement?.tagName)) return;
    if (e.code === "Space") {
      e.preventDefault();
      $("btn-play").click();
    } else if (e.code === "ArrowRight") {
      e.preventDefault();
      $("btn-next").click();
    } else if (e.code === "ArrowLeft") {
      e.preventDefault();
      $("btn-prev").click();
    } else if (e.key === "f" || e.key === "F") {
      $("btn-fit").click();
    } else if (e.key === "r" || e.key === "R") {
      if (state.mode === "wfc") $("wfc-rand-seed").click();
      else $("sim-rand-seed").click();
    }
  });

  const params = new URLSearchParams(window.location.search);
  if (params.get("theme") === "light") {
    state.theme = "light";
    document.documentElement.dataset.theme = "light";
    $("theme-toggle").textContent = "DARK SLATE";
  }
  const colorParam = params.get("color");
  if (colorParam && ["qwirkle", "age-heatmap", "player-territory", "organic-biome"].includes(colorParam)) {
    state.colorMode = colorParam;
    document.querySelectorAll(".chip").forEach((c) => c.classList.toggle("active", c.dataset.cm === colorParam));
  }
  if (params.has("seed")) {
    $("sim-seed").value = params.get("seed");
    $("wfc-seed").value = params.get("seed");
  }
  if (params.has("players")) {
    $("sim-players").value = params.get("players");
    $("sim-players-val").textContent = params.get("players");
  }
  if (params.has("stones")) {
    $("sim-stones").value = params.get("stones");
    $("sim-stones-val").textContent = params.get("stones");
  }
  if (params.has("size")) {
    const s = params.get("size");
    $("wfc-size").value = s;
    $("wfc-size-val").textContent = `${s}\u00d7${s}`;
  }
  if (params.get("guide") === "uniform" || params.get("guide") === "affinity") {
    $("wfc-guide").value = params.get("guide");
  }

  await init();
  state.ready = true;
  if (params.get("mode") === "wfc") {
    document.querySelectorAll(".tab").forEach((b) => b.classList.toggle("active", b.dataset.mode === "wfc"));
    $("params-sim").classList.add("hidden");
    $("params-wfc").classList.remove("hidden");
    forgeWfc();
  } else {
    forgeSim();
  }
  if (params.get("autoplay") === "1") {
    state.playing = true;
    $("btn-play").textContent = "PAUSE";
  }
  requestAnimationFrame(tick);
}

boot();
