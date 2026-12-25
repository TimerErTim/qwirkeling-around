import init, { WasmEngine } from "./pkg/qwirkle_wasm.js";
import { COLORS_DARK, THEMES } from "./palette.js";
import {
  computeTargetCamera,
  drawSparkline,
  renderFrame,
  snapCameraImmediate,
} from "./render.js";
import { replayLoadedTrace } from "./trace.js";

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
const wrap = $("canvas-wrap");
const wipeHandle = $("wipe-handle");

if (new URLSearchParams(window.location.search).get("embed") === "1") {
  document.body.classList.add("embed");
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
  const snap = state.mode === "trace"
    ? state.loadedSnapshots[clamped]
    : JSON.parse(state.engine.snapshot_at(clamped));
  const now = performance.now();
  const nextKeys = new Set();
  for (const pt of snap.tiles) {
    const k = `${pt.coord.x},${pt.coord.y}`;
    nextKeys.add(k);
    if (!state.prevTileKeys.has(k)) state.tileBirth.set(k, now);
  }
  state.prevTileKeys = nextKeys;
  state.curSnap = snap;
  if (state.autoZoom && !state.dragging) computeTargetCamera(state, wrap, snap);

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

  drawSparkline($("spark-tiles"), slice.map((p) => p.tiles), pal.gold, state.theme);
  drawSparkline($("spark-qwirkles"), slice.map((p) => p.qwirkles), "#37B24D", state.theme);
  drawSparkline($("spark-compact"), slice.map((p) => p.compactness || 0), pal.cyan, state.theme);
  drawSparkline($("spark-extra"), slice.map((p) => isWfc ? (p.entropy || 0) : (p.anchors || 0)), "#FF7A18", state.theme);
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
  snapCameraImmediate(state, wrap);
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
  snapCameraImmediate(state, wrap);
  $("status-badge").textContent = `WFC // ${sz}x${sz} ${affinity ? "AFFINITY" : "UNIFORM"}`;
}

function loadTrace(trace) {
  state.playing = false;
  $("btn-play").textContent = "PLAY";
  state.mode = "trace";
  state.loadedTrace = trace;
  const result = replayLoadedTrace(trace);
  state.loadedSnapshots = result.snapshots;
  state.loadedMetrics = result.metrics;
  loadCursor(state.loadedSnapshots.length - 1);
  snapCameraImmediate(state, wrap);
  $("status-badge").textContent = result.label;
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
    wipeHandle.classList.toggle("hidden", !state.wipeEnabled);
  });
  $("wipe-mode-b").addEventListener("change", (e) => { state.wipeModeB = e.target.value; });
  $("ov-anchors").addEventListener("change", (e) => { state.showAnchors = e.target.checked; });
  $("ov-highlights").addEventListener("change", (e) => { state.showHighlights = e.target.checked; });
  $("ov-domains").addEventListener("change", (e) => { state.showDomains = e.target.checked; });
  $("ov-autozoom").addEventListener("change", (e) => { state.autoZoom = e.target.checked; });

  $("btn-fit").addEventListener("click", () => snapCameraImmediate(state, wrap));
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
    snapCameraImmediate(state, wrap);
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
      loadTrace(trace);
    } catch (err) {
      $("status-badge").textContent = `ERR: ${err.message}`;
    }
  };
  $("trace-file").addEventListener("change", (e) => handleFile(e.target.files[0]));
  dz.addEventListener("dragover", (e) => { e.preventDefault(); dz.classList.add("dragover"); });
  dz.addEventListener("dragleave", () => dz.classList.remove("dragover"));
  dz.addEventListener("drop", (e) => { e.preventDefault(); dz.classList.remove("dragover"); handleFile(e.dataTransfer.files[0]); });

  // Canvas pan/zoom + hover inspector + wipe handle.
  wipeHandle.addEventListener("pointerdown", (e) => {
    e.stopPropagation();
    state.wiping = true;
    wipeHandle.setPointerCapture(e.pointerId);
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
  renderFrame(ctx, canvas, wrap, state, wipeHandle, ts);
  updateInspector();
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
