import init, { WasmEngine, render_snapshot_svg } from "./pkg/qwirkle_wasm.js";
import { COLORS_DARK, SHAPE_NAMES, THEMES, shapeSvgMarkup } from "./palette.js";
import {
  activeOverlays,
  computeTargetCamera,
  drawSparkline,
  renderFrame,
  snapCameraImmediate,
} from "./render.js";
import { loadSettings, parseSeed, saveSettings } from "./storage.js";
import { replayLoadedTrace } from "./trace.js";

const isEmbed = new URLSearchParams(window.location.search).get("embed") === "1";

const state = {
  ready: false,
  computing: false,
  genToken: 0,
  pumpTimer: null,
  pendingAutoplay: false,
  mode: "sim",          // "sim" | "wfc" | "trace"
  engine: null,
  metricsSeries: [],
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
  overlays: {
    sim: { anchors: true, highlights: true, autoFit: true },
    wfc: { domains: true, highlights: true },
    trace: { anchors: true, domains: true, highlights: true, autoFit: true },
  },
  manualCamera: false,
  cam: { cx: 0, cy: 0, cellSize: 44, targetCx: 0, targetCy: 0, targetCs: 44, lastW: 0, lastH: 0 },
  dragging: false,
  dragMoved: false,
  wiping: false,
  dragStart: { x: 0, y: 0, cx: 0, cy: 0 },
  hoverCell: null,
  lastInspectorKey: "",
  curSnap: null,
  prevTileKeys: new Set(),
  tileBirth: new Map(),
};

const $ = (id) => document.getElementById(id);
const canvas = $("board-canvas");
const ctx = canvas.getContext("2d");
const wrap = $("canvas-wrap");
const wipeHandle = $("wipe-handle");

if (isEmbed) {
  document.body.classList.add("embed");
}

function setRunStatus(text, cls, title = "") {
  const el = $("run-status");
  el.textContent = text;
  el.className = `status-pill ${cls}`;
  el.title = title;
}

function disposeEngine() {
  if (state.pumpTimer != null) {
    clearTimeout(state.pumpTimer);
    state.pumpTimer = null;
  }
  if (state.engine) {
    try { state.engine.free(); } catch { /* ignore already-freed handle */ }
    state.engine = null;
  }
}

function persistSettings() {
  if (isEmbed) return;
  saveSettings({
    mode: state.mode === "wfc" ? "wfc" : "sim",
    sim: {
      players: parseInt($("sim-players").value, 10),
      stones: parseInt($("sim-stones").value, 10),
      seed: parseSeed($("sim-seed").value),
      tiebreak: $("sim-tiebreak").value === "avoid5" ? "avoid5" : "lex",
      swap: parseInt($("sim-swap").value, 10),
    },
    wfc: {
      size: parseInt($("wfc-size").value, 10),
      selection: $("wfc-mode").value === "global" ? "global" : "frontier",
      guide: $("wfc-guide").value === "uniform" ? "uniform" : "affinity",
      emptyWeight: parseFloat($("wfc-empty").value),
      lineBonus: parseFloat($("wfc-bonus").value),
      seed: parseSeed($("wfc-seed").value),
      stopFrontier: $("wfc-stop-frontier").checked,
    },
    colorMode: state.colorMode,
    wipeEnabled: state.wipeEnabled,
    wipeModeB: state.wipeModeB,
    speed: parseInt($("speed").value, 10),
    overlays: state.overlays,
  });
}

function applySettingsToDom(s) {
  $("sim-players").value = s.sim.players;
  $("sim-players-val").textContent = s.sim.players;
  $("sim-stones").value = s.sim.stones;
  $("sim-stones-val").textContent = s.sim.stones;
  $("sim-seed").value = s.sim.seed;
  $("sim-tiebreak").value = s.sim.tiebreak;
  $("sim-swap").value = s.sim.swap;
  $("sim-swap-val").textContent = s.sim.swap;

  $("wfc-size").value = s.wfc.size;
  $("wfc-size-val").textContent = `${s.wfc.size}\u00d7${s.wfc.size}`;
  $("wfc-mode").value = s.wfc.selection;
  $("wfc-guide").value = s.wfc.guide;
  $("wfc-empty").value = s.wfc.emptyWeight;
  $("wfc-empty-val").textContent = s.wfc.emptyWeight;
  $("wfc-bonus").value = s.wfc.lineBonus;
  $("wfc-bonus-val").textContent = s.wfc.lineBonus;
  $("wfc-seed").value = s.wfc.seed;
  $("wfc-stop-frontier").checked = s.wfc.stopFrontier;

  state.colorMode = s.colorMode;
  document.querySelectorAll(".chip").forEach((c) => c.classList.toggle("active", c.dataset.cm === s.colorMode));

  state.wipeEnabled = s.wipeEnabled;
  $("wipe-enable").checked = s.wipeEnabled;
  $("wipe-controls").classList.toggle("hidden", !s.wipeEnabled);
  wipeHandle.classList.toggle("hidden", !s.wipeEnabled);

  state.wipeModeB = s.wipeModeB;
  $("wipe-mode-b").value = s.wipeModeB;

  $("speed").value = s.speed;
  state.overlays = structuredClone(s.overlays);
}

function isWfcActiveView() {
  if (state.mode === "wfc") return true;
  if (state.mode === "trace") return state.loadedTrace?.generator === "qwirkle_wfc";
  return false;
}

function syncModeUI() {
  document.querySelectorAll(".tab").forEach((b) => b.classList.toggle("active", b.dataset.mode === state.mode));
  $("params-sim").classList.toggle("hidden", state.mode !== "sim");
  $("params-wfc").classList.toggle("hidden", state.mode !== "wfc");
  $("params-trace").classList.toggle("hidden", state.mode !== "trace");

  const hasTrace = Boolean(state.loadedTrace);
  const wfcView = isWfcActiveView();
  const showOverlayControls = state.mode !== "trace" || hasTrace;

  $("ov-wrap-anchors").classList.toggle("hidden", !showOverlayControls || wfcView);
  $("ov-wrap-domains").classList.toggle("hidden", !showOverlayControls || !wfcView);
  $("ov-wrap-highlights").classList.toggle("hidden", !showOverlayControls);
  $("ov-wrap-autozoom").classList.toggle("hidden", !showOverlayControls || wfcView);
  $("overlays-empty").classList.toggle("hidden", showOverlayControls);

  const bucket = state.overlays[state.mode];
  if (bucket) {
    if ("anchors" in bucket) $("ov-anchors").checked = Boolean(bucket.anchors);
    if ("domains" in bucket) $("ov-domains").checked = Boolean(bucket.domains);
    $("ov-highlights").checked = Boolean(bucket.highlights);
    if ("autoFit" in bucket) $("ov-autozoom").checked = Boolean(bucket.autoFit);
  }

  $("legend-sim").classList.toggle("hidden", wfcView);
  $("legend-wfc").classList.toggle("hidden", !wfcView);
}

function totalSteps() {
  if (state.mode === "trace") return state.loadedSnapshots.length;
  return state.engine ? state.engine.len() : 0;
}

function syncPlaybackUI() {
  const total = totalSteps();
  const hasSteps = !state.computing && total > 1;
  $("timeline").disabled = !hasSteps;
  $("btn-play").disabled = !hasSteps;
  $("btn-reset").disabled = !hasSteps || state.cursor <= 0;
  $("btn-prev").disabled = !hasSteps || state.cursor <= 0;
  $("btn-next").disabled = !hasSteps || state.cursor >= total - 1;
  $("btn-end").disabled = !hasSteps || state.cursor >= total - 1;

  if (state.playing) {
    $("btn-play").textContent = "PAUSE";
  } else if (hasSteps && state.cursor >= total - 1) {
    $("btn-play").textContent = "REPLAY";
  } else {
    $("btn-play").textContent = "PLAY";
  }
}

function syncExportUI() {
  const canFrame = !state.computing && Boolean(state.curSnap);
  const canJson = !state.computing && (state.mode === "trace" ? Boolean(state.loadedTrace) : Boolean(state.engine));
  $("btn-export-png").disabled = !canFrame;
  $("btn-export-svg").disabled = !canFrame;
  $("btn-export-json").disabled = !canJson;
}

function clearTelemetryAndReadout() {
  $("timeline").max = 0;
  $("timeline").value = 0;
  $("step-readout").textContent = "STEP 0 / 0";
  $("stat-tiles").textContent = "0";
  $("stat-qwirkles").textContent = "0";
  $("stat-compact").textContent = "0.00";
  const wfcView = isWfcActiveView();
  $("stat-extra-label").textContent = wfcView ? "ENTROPY" : "FRONTIER";
  $("stat-extra").textContent = wfcView ? "0.00" : "0";
  for (const id of ["spark-tiles", "spark-qwirkles", "spark-compact", "spark-extra"]) {
    $(id).innerHTML = "";
  }
}

function loadCursor(idx) {
  const total = totalSteps();
  if (!total) {
    syncPlaybackUI();
    syncExportUI();
    return;
  }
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
  state.lastInspectorKey = "";
  if (activeOverlays(state).autoFit && !state.dragging) {
    computeTargetCamera(state, wrap, snap);
  }

  $("timeline").max = Math.max(0, total - 1);
  $("timeline").value = clamped;
  $("step-readout").textContent = `STEP ${clamped} / ${Math.max(0, total - 1)}`;
  updateStepFeed(clamped);
  updateTelemetry();
  syncPlaybackUI();
  syncExportUI();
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
  const series = state.mode === "trace" ? state.loadedMetrics : state.metricsSeries;
  const slice = series.slice(0, state.cursor + 1);
  const last = slice[slice.length - 1] || { tiles: 0, qwirkles: 0, compactness: 0, anchors: 0, entropy: 0 };
  const pal = THEMES[state.theme] || THEMES.dark;
  $("stat-tiles").textContent = last.tiles;
  $("stat-qwirkles").textContent = last.qwirkles;
  $("stat-compact").textContent = (last.compactness || 0).toFixed(2);
  const wfcView = isWfcActiveView();
  $("stat-extra-label").textContent = wfcView ? "ENTROPY" : "FRONTIER";
  $("stat-extra").textContent = wfcView ? (last.entropy || 0).toFixed(2) : (last.anchors || 0);

  drawSparkline($("spark-tiles"), slice.map((p) => p.tiles), pal.gold, state.theme);
  drawSparkline($("spark-qwirkles"), slice.map((p) => p.qwirkles), "#37B24D", state.theme);
  drawSparkline($("spark-compact"), slice.map((p) => p.compactness || 0), pal.cyan, state.theme);
  drawSparkline($("spark-extra"), slice.map((p) => wfcView ? (p.entropy || 0) : (p.anchors || 0)), "#FF7A18", state.theme);
}

function updateInspector() {
  const card = $("inspector-card");
  if (!state.hoverCell || !state.curSnap) {
    state.lastInspectorKey = "";
    card.classList.add("hidden");
    return;
  }
  const { x, y } = state.hoverCell;
  const key = `${state.mode}:${state.cursor}:${x}:${y}:${state.theme}`;
  if (key === state.lastInspectorKey) return;

  const tile = state.curSnap.tiles.find((t) => t.coord.x === x && t.coord.y === y);
  if (tile) {
    state.lastInspectorKey = key;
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
    state.lastInspectorKey = key;
    card.classList.remove("hidden");
    card.innerHTML =
      `<div class="ins-title">(${x}, ${y}) // SEALED EMPTY</div>` +
      `<div>Collapsed to Empty.</div>` +
      `<div>Terminates adjacent lines.</div>`;
    return;
  }
  if (dom && !dom.collapsed) {
    state.lastInspectorKey = key;
    let mask = 0n;
    try { mask = BigInt(dom.mask ?? 0); } catch { mask = 0n; }
    card.classList.remove("hidden");
    let cells = "";
    for (let i = 0; i < 36; i++) {
      const c = Math.floor(i / 6);
      const s = i % 6;
      const on = (mask & (1n << BigInt(i))) !== 0n;
      const glyph = shapeSvgMarkup(SHAPE_NAMES[s], on ? COLORS_DARK[c] : "currentColor");
      cells += `<div class="dom-cell ${on ? "on" : "off"}">${glyph}</div>`;
    }
    card.innerHTML =
      `<div class="ins-title">(${x}, ${y}) // SUPERPOSITION</div>` +
      `<div>LEGAL TILES: ${dom.tile_candidates} / 36</div>` +
      `<div>EMPTY OK: ${dom.allows_empty ? "YES" : "NO"}</div>` +
      `<div class="domain-mini">${cells}</div>`;
    return;
  }
  state.lastInspectorKey = "";
  card.classList.add("hidden");
}

function startGeneration(mode, createFn, badgeText) {
  if (!state.ready) return;
  const token = ++state.genToken;
  state.playing = false;
  state.computing = false;
  state.mode = mode;
  state.manualCamera = false;
  state.prevTileKeys.clear();
  state.tileBirth.clear();
  state.metricsSeries = [];
  state.curSnap = null;
  state.lastInspectorKey = "";
  disposeEngine();
  syncModeUI();
  clearTelemetryAndReadout();
  $("status-badge").textContent = badgeText;

  let engine;
  try {
    engine = createFn();
  } catch (err) {
    console.error("Failed to create engine:", err);
    setRunStatus("ERROR", "state-failed", err?.message || String(err));
    $("step-feed").textContent = `ERR: ${err?.message || err}`;
    syncPlaybackUI();
    syncExportUI();
    return;
  }

  state.engine = engine;
  state.computing = true;
  setRunStatus("COMPUTING", "state-computing");
  $("step-feed").textContent = "PRECOMPUTING FULL TIMELINE...";
  syncPlaybackUI();
  syncExportUI();

  const batch = mode === "wfc" ? 32 : 8;
  const pump = () => {
    if (token !== state.genToken || !state.engine) return;
    try {
      const start = performance.now();
      while (!state.engine.is_finished() && performance.now() - start < 12) {
        state.engine.step_many(batch);
      }
      const stepsDone = Math.max(0, state.engine.len() - 1);
      if (!state.engine.is_finished()) {
        setRunStatus(`COMPUTING · ${stepsDone}`, "state-computing");
        $("step-readout").textContent = `STEP 0 / ${stepsDone}`;
        state.pumpTimer = setTimeout(pump, 0);
        return;
      }

      state.pumpTimer = null;
      state.computing = false;
      state.metricsSeries = JSON.parse(state.engine.metrics_series_json());

      const kind = state.engine.status_kind();
      const reason = state.engine.status_reason();
      if (kind === "completed") {
        setRunStatus("COMPLETE", "state-complete");
      } else if (kind === "max_steps_reached") {
        setRunStatus("MAX STEPS", "state-warn");
      } else if (kind === "failed") {
        setRunStatus("FAILED", "state-failed", reason);
      } else {
        setRunStatus("STOPPED", "state-warn");
      }

      const total = totalSteps();
      if (state.pendingAutoplay && total > 1) {
        state.pendingAutoplay = false;
        loadCursor(0);
        snapCameraImmediate(state, wrap);
        state.playing = true;
        syncPlaybackUI();
      } else {
        state.pendingAutoplay = false;
        loadCursor(Math.min(1, total - 1));
        snapCameraImmediate(state, wrap);
      }
      if (kind === "failed" && reason) {
        $("step-feed").textContent = `FAILED: ${reason}`;
      }
    } catch (err) {
      console.error("Generation error:", err);
      state.pumpTimer = null;
      state.computing = false;
      state.pendingAutoplay = false;
      disposeEngine();
      setRunStatus("FAILED", "state-failed", err?.message || String(err));
      $("step-feed").textContent = `ERR: ${err?.message || err}`;
      syncPlaybackUI();
      syncExportUI();
    }
  };

  state.pumpTimer = setTimeout(pump, 0);
}

function forgeSim() {
  const players = parseInt($("sim-players").value, 10);
  const stones = parseInt($("sim-stones").value, 10);
  const seedStr = parseSeed($("sim-seed").value);
  $("sim-seed").value = seedStr;
  const seed = BigInt(seedStr);
  const swap = parseInt($("sim-swap").value, 10);
  const avoid5 = $("sim-tiebreak").value === "avoid5";
  startGeneration(
    "sim",
    () => WasmEngine.new_sim(players, seed, stones, swap, avoid5),
    `SOLVER // ${players}P SEED ${seedStr}`,
  );
}

function forgeWfc() {
  const sz = parseInt($("wfc-size").value, 10);
  const frontier = $("wfc-mode").value === "frontier";
  const affinity = $("wfc-guide").value === "affinity";
  const ew = parseFloat($("wfc-empty").value);
  const lb = parseFloat($("wfc-bonus").value);
  const seedStr = parseSeed($("wfc-seed").value);
  $("wfc-seed").value = seedStr;
  const seed = BigInt(seedStr);
  const stopF = $("wfc-stop-frontier").checked;
  startGeneration(
    "wfc",
    () => WasmEngine.new_wfc(sz, sz, seed, ew, frontier, affinity, lb, stopF),
    `WFC // ${sz}x${sz} ${affinity ? "AFFINITY" : "UNIFORM"}`,
  );
}

function loadTrace(trace) {
  state.genToken++;
  disposeEngine();
  state.computing = false;
  state.playing = false;
  state.mode = "trace";
  state.manualCamera = false;
  state.prevTileKeys.clear();
  state.tileBirth.clear();
  state.lastInspectorKey = "";
  state.loadedTrace = trace;
  const result = replayLoadedTrace(trace);
  state.loadedSnapshots = result.snapshots;
  state.loadedMetrics = result.metrics;
  syncModeUI();
  setRunStatus("COMPLETE", "state-complete");
  $("status-badge").textContent = result.label;
  loadCursor(Math.max(0, state.loadedSnapshots.length - 1));
  snapCameraImmediate(state, wrap);
}

function enterTraceTab() {
  state.genToken++;
  disposeEngine();
  state.computing = false;
  state.playing = false;
  state.mode = "trace";
  state.manualCamera = false;
  state.lastInspectorKey = "";
  syncModeUI();
  if (state.loadedTrace && state.loadedSnapshots.length > 0) {
    setRunStatus("COMPLETE", "state-complete");
    $("status-badge").textContent = `TRACE // ${state.loadedTrace.generator} v${state.loadedTrace.format_version}`;
    loadCursor(Math.min(state.cursor, state.loadedSnapshots.length - 1));
    snapCameraImmediate(state, wrap);
  } else {
    state.curSnap = null;
    clearTelemetryAndReadout();
    setRunStatus("NO TRACE", "state-empty");
    $("status-badge").textContent = "TRACE // DROP JSON";
    $("step-feed").textContent = "DROP OR CHOOSE A v2 TRACE JSON FILE";
    syncPlaybackUI();
    syncExportUI();
  }
}

function downloadBlob(content, filename, type) {
  const blob = content instanceof Blob ? content : new Blob([content], { type });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url; a.download = filename; a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function applySystemTheme(override) {
  const prefersLight = window.matchMedia && window.matchMedia("(prefers-color-scheme: light)").matches;
  const next = override === "light" || override === "dark" ? override : (prefersLight ? "light" : "dark");
  state.theme = next;
  state.lastInspectorKey = "";
  document.documentElement.dataset.theme = next;
  if (state.curSnap) updateTelemetry();
}

function wireEvents() {
  document.querySelectorAll(".tab").forEach((btn) => {
    btn.addEventListener("click", () => {
      const m = btn.dataset.mode;
      if (m === "sim") {
        forgeSim();
        persistSettings();
      } else if (m === "wfc") {
        forgeWfc();
        persistSettings();
      } else {
        enterTraceTab();
      }
    });
  });

  const bindVal = (id, outId, fmt = (v) => v) => {
    $(id).addEventListener("input", () => {
      $(outId).textContent = fmt($(id).value);
      persistSettings();
    });
  };
  bindVal("sim-players", "sim-players-val");
  bindVal("sim-stones", "sim-stones-val");
  bindVal("sim-swap", "sim-swap-val");
  bindVal("wfc-size", "wfc-size-val", (v) => `${v}\u00d7${v}`);
  bindVal("wfc-empty", "wfc-empty-val");
  bindVal("wfc-bonus", "wfc-bonus-val");

  for (const id of ["sim-seed", "sim-tiebreak", "wfc-mode", "wfc-guide", "wfc-seed", "wfc-stop-frontier", "speed"]) {
    $(id).addEventListener("change", persistSettings);
  }

  $("sim-rand-seed").addEventListener("click", () => {
    $("sim-seed").value = Math.floor(Math.random() * 100000);
    persistSettings();
    forgeSim();
  });
  $("wfc-rand-seed").addEventListener("click", () => {
    $("wfc-seed").value = Math.floor(Math.random() * 100000);
    persistSettings();
    forgeWfc();
  });
  $("btn-gen-sim").addEventListener("click", () => { persistSettings(); forgeSim(); });
  $("btn-gen-wfc").addEventListener("click", () => { persistSettings(); forgeWfc(); });

  document.querySelectorAll(".chip").forEach((c) => {
    c.addEventListener("click", () => {
      document.querySelectorAll(".chip").forEach((x) => x.classList.remove("active"));
      c.classList.add("active");
      state.colorMode = c.dataset.cm;
      persistSettings();
    });
  });

  $("wipe-enable").addEventListener("change", (e) => {
    state.wipeEnabled = e.target.checked;
    $("wipe-controls").classList.toggle("hidden", !state.wipeEnabled);
    wipeHandle.classList.toggle("hidden", !state.wipeEnabled);
    persistSettings();
  });
  $("wipe-mode-b").addEventListener("change", (e) => {
    state.wipeModeB = e.target.value;
    persistSettings();
  });

  $("ov-anchors").addEventListener("change", (e) => {
    const bucket = state.overlays[state.mode];
    if (bucket && "anchors" in bucket) {
      bucket.anchors = e.target.checked;
      persistSettings();
    }
  });
  $("ov-domains").addEventListener("change", (e) => {
    const bucket = state.overlays[state.mode];
    if (bucket && "domains" in bucket) {
      bucket.domains = e.target.checked;
      persistSettings();
    }
  });
  $("ov-highlights").addEventListener("change", (e) => {
    const bucket = state.overlays[state.mode];
    if (bucket) {
      bucket.highlights = e.target.checked;
      persistSettings();
    }
  });
  $("ov-autozoom").addEventListener("change", (e) => {
    const bucket = state.overlays[state.mode];
    if (bucket && "autoFit" in bucket) {
      bucket.autoFit = e.target.checked;
      if (e.target.checked && state.curSnap) {
        state.manualCamera = false;
        computeTargetCamera(state, wrap, state.curSnap);
      }
      persistSettings();
    }
  });

  $("btn-fit").addEventListener("click", () => {
    state.manualCamera = false;
    snapCameraImmediate(state, wrap);
  });
  $("btn-reset").addEventListener("click", () => {
    if (state.computing) return;
    state.playing = false;
    loadCursor(0);
  });
  $("btn-prev").addEventListener("click", () => {
    if (state.computing) return;
    state.playing = false;
    loadCursor(state.cursor - 1);
  });
  $("btn-next").addEventListener("click", () => {
    if (state.computing) return;
    state.playing = false;
    loadCursor(state.cursor + 1);
  });
  $("btn-end").addEventListener("click", () => {
    if (state.computing) return;
    state.playing = false;
    loadCursor(totalSteps() - 1);
    snapCameraImmediate(state, wrap);
  });
  $("btn-play").addEventListener("click", () => {
    const total = totalSteps();
    if (state.computing || total <= 1) return;
    if (state.playing) {
      state.playing = false;
    } else {
      if (state.cursor >= total - 1) loadCursor(0);
      state.playing = true;
    }
    syncPlaybackUI();
  });
  $("timeline").addEventListener("input", (e) => {
    if (state.computing) return;
    state.playing = false;
    loadCursor(parseInt(e.target.value, 10));
  });

  // Exports.
  $("btn-export-png").addEventListener("click", () => {
    if (state.computing || !state.curSnap) return;
    canvas.toBlob((blob) => { if (blob) downloadBlob(blob, `qwirkle_${state.mode}_${state.cursor}.png`, "image/png"); });
  });
  $("btn-export-svg").addEventListener("click", () => {
    if (state.computing || !state.curSnap) return;
    const ov = activeOverlays(state);
    try {
      const svg = state.mode === "trace"
        ? render_snapshot_svg(JSON.stringify(state.curSnap), state.colorMode, state.theme, ov.anchors, ov.domains, ov.highlights)
        : state.engine.export_svg(state.cursor, state.colorMode, state.theme, ov.anchors, ov.domains, ov.highlights);
      downloadBlob(svg, `qwirkle_${state.mode}_${state.cursor}.svg`, "image/svg+xml");
    } catch (err) {
      console.error("SVG export failed:", err);
      $("step-feed").textContent = `SVG ERR: ${err?.message || err}`;
    }
  });
  $("btn-export-json").addEventListener("click", () => {
    if (state.computing) return;
    if (state.mode !== "trace" && state.engine) {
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
      setRunStatus("FAILED", "state-failed", err?.message || String(err));
      $("status-badge").textContent = `ERR: ${err.message}`;
      $("step-feed").textContent = `TRACE ERR: ${err.message}`;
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
    state.dragMoved = false;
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
      const dx = e.clientX - state.dragStart.x;
      const dy = e.clientY - state.dragStart.y;
      if (!state.dragMoved && Math.hypot(dx, dy) < 4) return;
      state.dragMoved = true;
      state.manualCamera = true;
      const bucket = state.overlays[state.mode];
      if (bucket && "autoFit" in bucket && bucket.autoFit) {
        bucket.autoFit = false;
        $("ov-autozoom").checked = false;
        persistSettings();
      }
      state.cam.cx = state.dragStart.cx - dx / state.cam.cellSize;
      state.cam.cy = state.dragStart.cy - dy / state.cam.cellSize;
      state.cam.targetCx = state.cam.cx;
      state.cam.targetCy = state.cam.cy;
      return;
    }
    const gx = Math.floor(state.cam.cx + (e.clientX - rect.left - rect.width * 0.5) / state.cam.cellSize);
    const gy = Math.floor(state.cam.cy + (e.clientY - rect.top - rect.height * 0.5) / state.cam.cellSize);
    state.hoverCell = { x: gx, y: gy };
  });
  wrap.addEventListener("pointerup", () => { state.dragging = false; state.dragMoved = false; state.wiping = false; });
  wrap.addEventListener("pointerleave", () => { state.hoverCell = null; state.lastInspectorKey = ""; });
  wrap.addEventListener("wheel", (e) => {
    e.preventDefault();
    state.manualCamera = true;
    const bucket = state.overlays[state.mode];
    if (bucket && "autoFit" in bucket && bucket.autoFit) {
      bucket.autoFit = false;
      $("ov-autozoom").checked = false;
      persistSettings();
    }
    const factor = e.deltaY < 0 ? 1.12 : 0.89;
    state.cam.cellSize = Math.max(4, Math.min(96, state.cam.cellSize * factor));
    state.cam.targetCs = state.cam.cellSize;
  }, { passive: false });

  window.addEventListener("resize", () => {
    if (!state.curSnap) return;
    if (activeOverlays(state).autoFit || (isWfcActiveView() && !state.manualCamera)) {
      computeTargetCamera(state, wrap, state.curSnap);
      if (isWfcActiveView()) snapCameraImmediate(state, wrap);
    }
  });
}

function tick(ts) {
  try {
    const dt = state.lastTs ? Math.min(0.1, (ts - state.lastTs) / 1000) : 0.016;
    state.lastTs = ts;
    if (state.playing && !state.computing) {
      const rate = parseInt($("speed").value, 10);
      state.accum += dt * rate;
      const steps = Math.floor(state.accum);
      if (steps >= 1) {
        state.accum -= steps;
        const total = totalSteps();
        if (state.cursor + 1 >= total) {
          state.playing = false;
          syncPlaybackUI();
        } else {
          loadCursor(Math.min(total - 1, state.cursor + steps));
        }
      }
    }
    renderFrame(ctx, canvas, wrap, state, wipeHandle, ts, dt);
    updateInspector();
  } catch (err) {
    console.error("Render loop error:", err);
    state.playing = false;
    setRunStatus("ERROR", "state-failed", err?.message || String(err));
    $("step-feed").textContent = `RENDER ERR: ${err?.message || err}`;
    syncPlaybackUI();
  } finally {
    requestAnimationFrame(tick);
  }
}

async function boot() {
  const params = new URLSearchParams(window.location.search);
  const urlTheme = params.get("theme");
  applySystemTheme(urlTheme);
  if (!urlTheme && window.matchMedia) {
    window.matchMedia("(prefers-color-scheme: light)").addEventListener("change", () => applySystemTheme(null));
  }

  const settings = loadSettings();
  applySettingsToDom(settings);

  const colorParam = params.get("color");
  if (colorParam && ["qwirkle", "age-heatmap", "player-territory", "organic-biome"].includes(colorParam)) {
    state.colorMode = colorParam;
    document.querySelectorAll(".chip").forEach((c) => c.classList.toggle("active", c.dataset.cm === colorParam));
  }
  if (params.has("seed")) {
    const s = parseSeed(params.get("seed"));
    $("sim-seed").value = s;
    $("wfc-seed").value = s;
  }
  if (params.has("players")) {
    $("sim-players").value = params.get("players");
    $("sim-players-val").textContent = params.get("players");
  }
  if (params.has("stones")) {
    const raw = Number(params.get("stones"));
    if (Number.isFinite(raw)) {
      const clamped = Math.max(36, Math.min(2048, Math.round(raw)));
      $("sim-stones").value = String(clamped);
      $("sim-stones-val").textContent = String(clamped);
    }
  }
  if (params.has("size")) {
    const raw = Number(params.get("size"));
    if (Number.isFinite(raw)) {
      const clamped = Math.max(8, Math.min(64, Math.round(raw / 2) * 2));
      $("wfc-size").value = String(clamped);
      $("wfc-size-val").textContent = `${clamped}\u00d7${clamped}`;
    }
  }
  if (params.get("guide") === "uniform" || params.get("guide") === "affinity") {
    $("wfc-guide").value = params.get("guide");
  }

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
      else if (state.mode === "sim") $("sim-rand-seed").click();
    }
  });

  state.pendingAutoplay = params.get("autoplay") === "1";
  const initialMode = params.get("mode") === "wfc"
    ? "wfc"
    : params.get("mode") === "sim"
      ? "sim"
      : settings.mode;
  state.mode = initialMode;
  syncModeUI();
  syncPlaybackUI();
  syncExportUI();

  try {
    await init();
    state.ready = true;
    if (initialMode === "wfc") {
      forgeWfc();
    } else {
      forgeSim();
    }
  } catch (err) {
    console.error("WASM init failed:", err);
    setRunStatus("FAILED", "state-failed", err?.message || String(err));
    $("status-badge").textContent = "WASM INIT FAILED";
    $("step-feed").textContent = `ERR: ${err?.message || err}`;
  } finally {
    requestAnimationFrame(tick);
  }
}

boot();
