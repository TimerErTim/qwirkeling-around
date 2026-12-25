import { COLOR_INDEX, SHAPE_NAMES } from "./palette.js";

const COLOR_KEYS = Object.keys(COLOR_INDEX);

export function replayLoadedTrace(trace) {
  const snapshots = [];
  const metrics = [];
  const bounds = trace.final_bounds || trace.final_snapshot?.bounds || { min_x: 0, max_x: 10, min_y: 0, max_y: 10 };

  if (trace.generator === "qwirkle_wfc") {
    const w = bounds.max_x - bounds.min_x + 1;
    const h = bounds.max_y - bounds.min_y + 1;
    const ALL = (1n << 37n) - 1n;
    const EMPTY = 1n << 36n;
    const grid = new Array(w * h).fill(ALL);
    const stepTiles = new Map();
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
      snapshots.push({
        step_index: stepIdx, bounds, tiles, anchors: [], highlighted, highlight_kind: highlightKind, propagated, completed_qwirkles: qwirkles, cell_domains: doms,
        metrics: { tile_count: tiles.length, qwirkle_count: 0, compactness: 0 },
      });
      metrics.push({ step: stepIdx, tiles: tiles.length, qwirkles: 0, compactness: 0, anchors: 0, entropy });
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
          grid.fill(ALL);
          stepTiles.clear();
        } else if (ev.domain_deltas) {
          for (const d of ev.domain_deltas) {
            const idx = (d.coord.y - bounds.min_y) * w + (d.coord.x - bounds.min_x);
            grid[idx] = BigInt(d.after_mask);
            const m = grid[idx];
            const key = `${d.coord.x},${d.coord.y}`;
            if ((m & (m - 1n)) === 0n && m !== EMPTY && m !== 0n) {
              let ti = 0;
              for (let b = 0; b < 36; b++) if (m === (1n << BigInt(b))) { ti = b; break; }
              const color = COLOR_KEYS[Math.floor(ti / 6)];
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
      snapshots[snapshots.length - 1] = trace.final_snapshot;
      metrics[metrics.length - 1].compactness = trace.final_snapshot.metrics.compactness;
      metrics[metrics.length - 1].qwirkles = trace.final_snapshot.metrics.qwirkle_count;
    }
  } else {
    const tiles = [];
    let qCount = 0;
    let b = null;
    snapshots.push({ step_index: 0, bounds, tiles: [], anchors: [], highlighted: [], completed_qwirkles: [], metrics: { tile_count: 0, qwirkle_count: 0, compactness: 0 } });
    metrics.push({ step: 0, tiles: 0, qwirkles: 0, compactness: 0, anchors: 0, entropy: 0 });
    for (const rec of trace.records) {
      const ev = rec.event;
      if (ev.kind === "qwirkle_turn") {
        const hi = [];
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
        snapshots.push({
          step_index: ev.turn_index + 1, bounds: b || bounds, tiles: tiles.slice(), anchors: [],
          highlighted: hi, completed_qwirkles: cq,
          metrics: { tile_count: tiles.length, qwirkle_count: qCount, compactness: rec.snapshot?.metrics?.compactness || 0 },
        });
        metrics.push({
          step: ev.turn_index + 1, tiles: tiles.length, qwirkles: qCount,
          compactness: rec.snapshot?.metrics?.compactness || 0, anchors: ev.anchor_count || 0, entropy: 0,
        });
      }
    }
    if (trace.final_snapshot && snapshots.length) {
      snapshots[snapshots.length - 1] = trace.final_snapshot;
    }
  }

  return {
    snapshots,
    metrics,
    label: `TRACE // ${trace.generator} v${trace.format_version}`,
  };
}
