const STORAGE_KEY = "qwirkeling-around:settings:v1";
const VALID_COLOR_MODES = new Set(["qwirkle", "age-heatmap", "player-territory", "organic-biome"]);
const MAX_U64 = 18446744073709551615n;

export const DEFAULT_SETTINGS = {
  mode: "sim",
  sim: {
    players: 4,
    stones: 144,
    seed: "42",
    tiebreak: "lex",
    swap: 0,
  },
  wfc: {
    size: 18,
    selection: "frontier",
    guide: "affinity",
    emptyWeight: 2.5,
    lineBonus: 2.5,
    seed: "42",
    stopFrontier: false,
  },
  colorMode: "qwirkle",
  wipeEnabled: false,
  wipeModeB: "organic-biome",
  speed: 18,
  overlays: {
    sim: { anchors: true, highlights: true, autoFit: true },
    wfc: { domains: true, highlights: true },
    trace: { anchors: true, domains: true, highlights: true, autoFit: true },
  },
};

function clampNum(val, min, max, fallback) {
  const n = Number(val);
  if (!Number.isFinite(n)) return fallback;
  return Math.max(min, Math.min(max, n));
}

function asBool(val, fallback) {
  return typeof val === "boolean" ? val : fallback;
}

export function parseSeed(raw) {
  const s = String(raw ?? "").trim();
  if (!/^\d+$/.test(s)) return "42";
  try {
    const v = BigInt(s);
    if (v > MAX_U64) return MAX_U64.toString();
    return v.toString();
  } catch {
    return "42";
  }
}

export function loadSettings() {
  const base = structuredClone(DEFAULT_SETTINGS);
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return base;
    const data = JSON.parse(raw);
    if (!data || typeof data !== "object") return base;

    if (data.mode === "sim" || data.mode === "wfc") base.mode = data.mode;
    if (data.sim && typeof data.sim === "object") {
      base.sim.players = Math.round(clampNum(data.sim.players, 1, 12, base.sim.players));
      base.sim.stones = Math.round(clampNum(data.sim.stones, 36, 2048, base.sim.stones));
      base.sim.seed = parseSeed(data.sim.seed);
      base.sim.tiebreak = data.sim.tiebreak === "avoid5" ? "avoid5" : "lex";
      base.sim.swap = Math.round(clampNum(data.sim.swap, 0, 12, base.sim.swap));
    }
    if (data.wfc && typeof data.wfc === "object") {
      base.wfc.size = Math.round(clampNum(data.wfc.size, 8, 64, base.wfc.size));
      base.wfc.selection = data.wfc.selection === "global" ? "global" : "frontier";
      base.wfc.guide = data.wfc.guide === "uniform" ? "uniform" : "affinity";
      base.wfc.emptyWeight = clampNum(data.wfc.emptyWeight, 0.5, 12, base.wfc.emptyWeight);
      base.wfc.lineBonus = clampNum(data.wfc.lineBonus, 0, 8, base.wfc.lineBonus);
      base.wfc.seed = parseSeed(data.wfc.seed);
      base.wfc.stopFrontier = asBool(data.wfc.stopFrontier, base.wfc.stopFrontier);
    }
    if (VALID_COLOR_MODES.has(data.colorMode)) base.colorMode = data.colorMode;
    base.wipeEnabled = asBool(data.wipeEnabled, base.wipeEnabled);
    if (VALID_COLOR_MODES.has(data.wipeModeB)) base.wipeModeB = data.wipeModeB;
    base.speed = Math.round(clampNum(data.speed, 1, 60, base.speed));

    if (data.overlays && typeof data.overlays === "object") {
      if (data.overlays.sim && typeof data.overlays.sim === "object") {
        base.overlays.sim.anchors = asBool(data.overlays.sim.anchors, base.overlays.sim.anchors);
        base.overlays.sim.highlights = asBool(data.overlays.sim.highlights, base.overlays.sim.highlights);
        base.overlays.sim.autoFit = asBool(data.overlays.sim.autoFit, base.overlays.sim.autoFit);
      }
      if (data.overlays.wfc && typeof data.overlays.wfc === "object") {
        base.overlays.wfc.domains = asBool(data.overlays.wfc.domains, base.overlays.wfc.domains);
        base.overlays.wfc.highlights = asBool(data.overlays.wfc.highlights, base.overlays.wfc.highlights);
      }
      if (data.overlays.trace && typeof data.overlays.trace === "object") {
        base.overlays.trace.anchors = asBool(data.overlays.trace.anchors, base.overlays.trace.anchors);
        base.overlays.trace.domains = asBool(data.overlays.trace.domains, base.overlays.trace.domains);
        base.overlays.trace.highlights = asBool(data.overlays.trace.highlights, base.overlays.trace.highlights);
        base.overlays.trace.autoFit = asBool(data.overlays.trace.autoFit, base.overlays.trace.autoFit);
      }
    }
  } catch {
    return base;
  }
  return base;
}

export function saveSettings(settings) {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // Ignore storage quota or privacy-mode errors.
  }
}
