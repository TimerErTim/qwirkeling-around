import { COLORS_DARK, SHAPE_NAMES, THEMES, tileColors } from "./palette.js";

export function activeOverlays(state) {
  if (state.mode === "wfc") {
    return {
      anchors: false,
      domains: Boolean(state.overlays.wfc.domains),
      highlights: Boolean(state.overlays.wfc.highlights),
      autoFit: false,
    };
  }
  if (state.mode === "trace") {
    const isWfc = state.loadedTrace?.generator === "qwirkle_wfc";
    return {
      anchors: !isWfc && Boolean(state.overlays.trace.anchors),
      domains: isWfc && Boolean(state.overlays.trace.domains),
      highlights: Boolean(state.overlays.trace.highlights),
      autoFit: !isWfc && Boolean(state.overlays.trace.autoFit),
    };
  }
  return {
    anchors: Boolean(state.overlays.sim.anchors),
    domains: false,
    highlights: Boolean(state.overlays.sim.highlights),
    autoFit: Boolean(state.overlays.sim.autoFit),
  };
}

export function drawShape(ctx, shape, x, y, size, fill, alpha) {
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

export function resizeCanvas(canvas, wrap, ctx) {
  const dpr = window.devicePixelRatio || 1;
  const w = wrap.clientWidth;
  const h = wrap.clientHeight;
  if (w <= 0 || h <= 0) return { w: 0, h: 0 };
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  return { w, h };
}

export function computeTargetCamera(state, wrap, snap) {
  const w = wrap.clientWidth;
  const h = wrap.clientHeight;
  if (w <= 0 || h <= 0) return false;
  const raw = snap?.bounds;
  const validBounds = raw
    && Number.isFinite(raw.min_x)
    && Number.isFinite(raw.max_x)
    && Number.isFinite(raw.min_y)
    && Number.isFinite(raw.max_y)
    && raw.max_x >= raw.min_x
    && raw.max_y >= raw.min_y;
  const b = validBounds ? raw : { min_x: -4, max_x: 4, min_y: -4, max_y: 4 };
  const pad = 1.5;
  const bw = Math.max(1, b.max_x - b.min_x + 1 + pad * 2);
  const bh = Math.max(1, b.max_y - b.min_y + 1 + pad * 2);
  state.cam.targetCx = (b.min_x + b.max_x + 1) * 0.5;
  state.cam.targetCy = (b.min_y + b.max_y + 1) * 0.5;
  state.cam.targetCs = Math.max(4, Math.min(64, Math.min(w / bw, h / bh)));
  return true;
}

export function snapCameraImmediate(state, wrap) {
  if (!computeTargetCamera(state, wrap, state.curSnap)) return;
  state.cam.cx = state.cam.targetCx;
  state.cam.cy = state.cam.targetCy;
  state.cam.cellSize = state.cam.targetCs;
  state.cam.lastW = wrap.clientWidth;
  state.cam.lastH = wrap.clientHeight;
}

function parseMask(raw) {
  try {
    return BigInt(raw ?? 0);
  } catch {
    return 0n;
  }
}

export function renderPass(ctx, state, snap, mode, w, h, now) {
  const pal = THEMES[state.theme] || THEMES.dark;
  const ov = activeOverlays(state);
  ctx.fillStyle = pal.bg;
  ctx.fillRect(0, 0, w, h);

  const cs = Number.isFinite(state.cam.cellSize) && state.cam.cellSize >= 1 ? state.cam.cellSize : 44;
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
  if (ov.domains && snap.cell_domains && cs >= 12) {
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

      const mask = parseMask(dom.mask);
      if (constrained && dom.tile_candidates > 0) {
        const items = [];
        for (let i = 0; i < 36; i++) {
          if ((mask & (1n << BigInt(i))) !== 0n) items.push(i);
        }
        const count = Math.max(1, items.length);
        const inset = cs * 0.11;
        const span = Math.max(1, cs - inset * 2);
        const cols = Math.max(1, Math.ceil(Math.sqrt(count)));
        const rows = Math.max(1, Math.ceil(count / cols));
        const step = span / Math.max(cols, rows);
        const symBox = Math.min(step * 1.16, cs * 0.68);
        const gridH = rows * step;
        for (let idx = 0; idx < items.length; idx++) {
          const ti = items[idx];
          const c = Math.floor(ti / 6);
          const s = ti % 6;
          const row = Math.floor(idx / cols);
          const col = idx % cols;
          const rowLen = row + 1 === rows ? count - row * cols : cols;
          const rowW = rowLen * step;
          const cx = ox + cs * 0.5 - rowW * 0.5 + (col + 0.5) * step;
          const cy = oy + cs * 0.5 - gridH * 0.5 + (row + 0.5) * step;
          if (step >= 4.0) {
            drawShape(ctx, SHAPE_NAMES[s], cx - symBox * 0.5, cy - symBox * 0.5, symBox, COLORS_DARK[c], 1.0);
          } else {
            const pip = Math.max(1, step * 0.72);
            ctx.fillStyle = COLORS_DARK[c];
            ctx.fillRect(cx - pip * 0.5, cy - pip * 0.5, pip, pip);
          }
        }
      } else {
        const inset = cs * 0.14;
        const step = (cs - inset * 2) / 6;
        const pip = Math.max(1.2, step * 0.68);
        const po = (step - pip) * 0.5;
        ctx.save();
        ctx.globalAlpha = 0.42;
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
  }

  // Sharp diamond anchors.
  if (ov.anchors && snap.anchors && cs >= 10) {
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
      drawShape(ctx, pt.tile.shape, tx + rel, ty + rel, size, pal.ink, 0.85);
    }
    drawShape(ctx, pt.tile.shape, tx, ty, size, tc.glyph, tc.alpha);
  }

  // Completed 6-tile Qwirkle celebration frames.
  if (ov.highlights && snap.completed_qwirkles) {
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
  if (ov.highlights && snap.propagated) {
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
  if (ov.highlights && snap.highlighted) {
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

export function renderFrame(ctx, canvas, wrap, state, wipeHandle, now, dt) {
  const { w, h } = resizeCanvas(canvas, wrap, ctx);
  if (w <= 0 || h <= 0) return;

  const ov = activeOverlays(state);
  if (ov.autoFit && !state.dragging && state.curSnap) {
    if (state.cam.lastW !== w || state.cam.lastH !== h) {
      computeTargetCamera(state, wrap, state.curSnap);
      state.cam.lastW = w;
      state.cam.lastH = h;
    }
    const k = 1 - Math.exp(-Math.min(0.1, dt || 0.016) * 10);
    state.cam.cx += (state.cam.targetCx - state.cam.cx) * k;
    state.cam.cy += (state.cam.targetCy - state.cam.cy) * k;
    state.cam.cellSize += (state.cam.targetCs - state.cam.cellSize) * k;
  }

  if (state.wipeEnabled && state.curSnap) {
    const splitX = Math.round(w * state.wipeFrac);
    ctx.save();
    ctx.beginPath(); ctx.rect(0, 0, splitX, h); ctx.clip();
    renderPass(ctx, state, state.curSnap, state.colorMode, w, h, now);
    ctx.restore();
    ctx.save();
    ctx.beginPath(); ctx.rect(splitX, 0, w - splitX, h); ctx.clip();
    renderPass(ctx, state, state.curSnap, state.wipeModeB, w, h, now);
    ctx.restore();
    wipeHandle.style.left = `${state.wipeFrac * 100}%`;
  } else {
    renderPass(ctx, state, state.curSnap, state.colorMode, w, h, now);
  }
}

export function drawSparkline(svgEl, values, color, theme) {
  const w = 220, h = 48, pad = 4;
  if (!values.length) {
    svgEl.innerHTML = "";
    return;
  }
  const min = 0;
  const max = Math.max(...values, 1);
  const pts = values.map((v, i) => {
    const x = values.length === 1 ? w : pad + (i / (values.length - 1)) * (w - pad * 2);
    const y = h - pad - ((v - min) / (max - min)) * (h - pad * 2);
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  }).join(" ");
  const pal = THEMES[theme] || THEMES.dark;
  svgEl.innerHTML = `<polyline points="${pts}" fill="none" stroke="${pal.ink}" stroke-width="4.5" stroke-linejoin="miter"/>` +
    `<polyline points="${pts}" fill="none" stroke="${color}" stroke-width="2.5" stroke-linejoin="miter"/>`;
}
