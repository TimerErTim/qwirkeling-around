export const COLORS_DARK = ["#F03E3E", "#FF7A18", "#FFD43B", "#37B24D", "#339AF0", "#AE3EC9"];

export const PLAYER_COLORS = [
  "#F03E3E", "#339AF0", "#37B24D", "#FFD43B", "#AE3EC9", "#FF7A18",
  "#22B8CF", "#E64980", "#94D82D", "#5C7CFA", "#E8590C", "#12B886",
];

export const BIOME_COLORS = {
  red: "#B84A39",
  orange: "#D9913B",
  yellow: "#C7B64C",
  green: "#2B6B46",
  blue: "#1F648A",
  purple: "#6C5682",
};

export const COLOR_INDEX = { red: 0, orange: 1, yellow: 2, green: 3, blue: 4, purple: 5 };

export const SHAPE_NAMES = ["circle", "four_point_star", "diamond", "square", "eight_point_star", "clover"];

export const HEAT_STOPS = [
  [255, 243, 191],
  [255, 212, 59],
  [247, 103, 7],
  [166, 30, 77],
  [43, 27, 61],
];

export const THEMES = {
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

function lerpRgb(a, b, t) {
  const c = (i) => Math.round(a[i] + (b[i] - a[i]) * t);
  return `rgb(${c(0)},${c(1)},${c(2)})`;
}

function hexToRgb(hex) {
  const v = parseInt(hex.slice(1), 16);
  return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
}

export function harmoniousGlyph(hex, mode) {
  const rgb = hexToRgb(hex.startsWith("#") ? hex : "#201E1B");
  const lum = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
  const target = lum >= 145 ? [9, 8, 7] : [244, 239, 226];
  const k = lum >= 145 ? 0.78 : 0.80;
  const alpha = mode === "age-heatmap" ? 0.40 : mode === "organic-biome" ? 0.50 : 0.65;
  return { color: lerpRgb(rgb, target, k), alpha };
}

export function resolveHeatGlyph(t) {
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

export function tileColors(pt, mode, pal, maxStep) {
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

function starPoints(pts, outer, inner) {
  const out = [];
  for (let i = 0; i < pts * 2; i++) {
    const a = -Math.PI / 2 + i * (Math.PI / pts);
    const r = i % 2 === 0 ? outer : inner;
    out.push(`${(50 + r * Math.cos(a)).toFixed(1)},${(50 + r * Math.sin(a)).toFixed(1)}`);
  }
  return out.join(" ");
}

const FOUR_STAR_PTS = starPoints(4, 38, 14);
const EIGHT_STAR_PTS = starPoints(8, 37, 19);

export function shapeSvgMarkup(shape, fill) {
  let body = "";
  if (shape === "circle") {
    body = `<circle cx="50" cy="50" r="31" fill="${fill}"/>`;
  } else if (shape === "square") {
    body = `<rect x="22" y="22" width="56" height="56" fill="${fill}"/>`;
  } else if (shape === "diamond") {
    body = `<polygon points="50,14 86,50 50,86 14,50" fill="${fill}"/>`;
  } else if (shape === "four_point_star") {
    body = `<polygon points="${FOUR_STAR_PTS}" fill="${fill}"/>`;
  } else if (shape === "eight_point_star") {
    body = `<polygon points="${EIGHT_STAR_PTS}" fill="${fill}"/>`;
  } else if (shape === "clover") {
    body =
      `<circle cx="50" cy="50" r="14" fill="${fill}"/>` +
      `<circle cx="50" cy="31" r="14.5" fill="${fill}"/>` +
      `<circle cx="69" cy="50" r="14.5" fill="${fill}"/>` +
      `<circle cx="50" cy="69" r="14.5" fill="${fill}"/>` +
      `<circle cx="31" cy="50" r="14.5" fill="${fill}"/>`;
  }
  return `<svg class="dom-glyph" viewBox="10 10 80 80" aria-hidden="true">${body}</svg>`;
}
