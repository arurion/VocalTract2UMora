// SPDX-License-Identifier: GPL-3.0-or-later
// Canvas drawing of the scrub view: the sagittal section and the two time graphs.
import { colors, fitCanvas, FONT, niceTicks, fmtTick, PAD } from "./plots";
import type { PreviewData } from "./preview-types";

function polyline(ctx: CanvasRenderingContext2D, pts: Float64Array, xy: (x: number, y: number) => [number, number]) {
  ctx.beginPath();
  for (let i = 0; i < pts.length; i += 2) {
    const [x, y] = xy(pts[i], pts[i + 1]);
    i ? ctx.lineTo(x, y) : ctx.moveTo(x, y);
  }
  ctx.stroke();
}

/** Sagittal section of one frame: palate and teeth above, jaw and lips below, the tongue
 * midline with the points that touch the palate or the teeth highlighted. */
export function drawSagittal(c: HTMLCanvasElement, d: PreviewData, frame: number): void {
  const ctx = fitCanvas(c);
  const col = colors();
  const W = c.clientWidth, H = c.clientHeight;
  ctx.clearRect(0, 0, W, H);
  const [x0, y0, x1, y1] = d.bounds;
  const m = 18;
  const s = Math.min((W - 2 * m) / (x1 - x0), (H - 2 * m - 14) / (y1 - y0));
  const ox = (W - (x1 - x0) * s) / 2, oy = m + (H - 2 * m - 14 - (y1 - y0) * s) / 2;
  // x: toward the lips, y: up
  const xy = (x: number, y: number): [number, number] => [ox + (x - x0) * s, oy + (y1 - y) * s];

  ctx.lineJoin = "round"; ctx.lineCap = "round";
  ctx.strokeStyle = col.soft; ctx.lineWidth = 3;
  polyline(ctx, d.upper[frame], xy);
  polyline(ctx, d.lower[frame], xy);

  const tongue = d.tongue[frame];
  ctx.strokeStyle = col.line; ctx.lineWidth = 4;
  polyline(ctx, tongue, xy);

  // contact: a halo and a dot on every touching point of the tongue
  ctx.save();
  ctx.fillStyle = col.accent; ctx.shadowColor = col.accent; ctx.shadowBlur = 14;
  for (const k of d.contact[frame]) {
    const [px, py] = xy(tongue[2 * k], tongue[2 * k + 1]);
    ctx.beginPath(); ctx.arc(px, py, 5, 0, Math.PI * 2); ctx.fill();
  }
  ctx.restore();

  ctx.font = FONT; ctx.fillStyle = col.axis; ctx.textBaseline = "alphabetic";
  ctx.textAlign = "left"; ctx.fillText("← のど", m, H - 4);
  ctx.textAlign = "right"; ctx.fillText("くちびる →", W - m, H - 4);
}

export interface SeriesOptions {
  values: Float64Array;
  /** "log": a log axis down to `floor` (a closed tract sits on the floor); "linear": from 0. */
  scale: "log" | "linear";
  floor?: number;
  /** A level drawn as a dashed line with a label (e.g. the closure threshold). */
  threshold?: { value: number; label: string };
  /** Time spans drawn as a band behind the curve (e.g. the closures). */
  spans?: [number, number][];
}

/** Moving average over `windowS` seconds (the glottal area swings with every vocal fold cycle;
 * its mean shows how far the glottis is open). */
export function movingMean(values: Float64Array, times: Float64Array, windowS: number): Float64Array {
  const n = values.length, out = new Float64Array(n), cum = new Float64Array(n + 1);
  for (let i = 0; i < n; i++) cum[i + 1] = cum[i] + values[i];
  let a = 0, b = 0;
  for (let i = 0; i < n; i++) {
    while (times[a] < times[i] - windowS / 2) a++;
    while (b < n && times[b] <= times[i] + windowS / 2) b++;
    out[i] = (cum[b] - cum[a]) / Math.max(1, b - a);
  }
  return out;
}

/** Closed spans of the tract (the narrowest cross-section is below the threshold). */
export function closedSpans(d: PreviewData): [number, number][] {
  const spans: [number, number][] = [];
  let from: number | null = null;
  for (let i = 0; i < d.traceTimes.length; i++) {
    if (d.minArea[i] < d.closureArea) { if (from === null) from = d.traceTimes[i]; }
    else if (from !== null) { spans.push([from, d.traceTimes[i]]); from = null; }
  }
  if (from !== null) spans.push([from, d.duration]);
  return spans;
}

/** A value over time with mora boundaries, optional bands and the cursor. */
export function drawSeries(c: HTMLCanvasElement, d: PreviewData, o: SeriesOptions, cursorT: number): number {
  const ctx = fitCanvas(c);
  const col = colors();
  const W = c.clientWidth, H = c.clientHeight;
  ctx.clearRect(0, 0, W, H);
  const x0 = PAD.l, x1 = W - PAD.r, y0 = PAD.t, y1 = H - PAD.b;
  const xOf = (t: number) => x0 + (t / d.duration) * (x1 - x0);

  let lo: number, hi: number, yOf: (v: number) => number, ticks: number[];
  if (o.scale === "log") {
    const floor = o.floor ?? 0.01;
    let mx = floor * 10;
    for (const v of o.values) mx = Math.max(mx, v);
    lo = Math.log10(floor); hi = Math.ceil(Math.log10(mx));
    yOf = (v) => y1 - ((Math.log10(Math.max(v, floor)) - lo) / (hi - lo)) * (y1 - y0);
    ticks = []; for (let e = Math.ceil(lo); e <= hi; e++) ticks.push(10 ** e);
  } else {
    let mx = 0; for (const v of o.values) mx = Math.max(mx, v);
    lo = 0; hi = mx > 0 ? mx * 1.15 : 1;
    yOf = (v) => y1 - ((v - lo) / (hi - lo)) * (y1 - y0);
    ticks = niceTicks(lo, hi, 3);
  }

  // bands first, so that everything else lies over them
  if (o.spans) {
    ctx.fillStyle = col.accent; ctx.globalAlpha = 0.16;
    for (const [a, b] of o.spans) ctx.fillRect(xOf(a), y0, Math.max(1.5, xOf(b) - xOf(a)), y1 - y0);
    ctx.globalAlpha = 1;
  }
  // mora boundaries
  ctx.strokeStyle = col.guide; ctx.lineWidth = 1;
  for (const m of d.morae) { ctx.beginPath(); ctx.moveTo(xOf(m.start), y0); ctx.lineTo(xOf(m.start), y1); ctx.stroke(); }

  ctx.font = FONT; ctx.fillStyle = col.axis; ctx.textAlign = "right"; ctx.textBaseline = "middle";
  for (const v of ticks) { ctx.fillText(fmtTick(v), x0 - 6, yOf(v)); ctx.beginPath(); ctx.moveTo(x0, yOf(v)); ctx.lineTo(x0 + 4, yOf(v)); ctx.strokeStyle = col.axis; ctx.stroke(); }
  ctx.textAlign = "center"; ctx.textBaseline = "alphabetic";
  const step = d.duration > 4 ? 1 : 0.5;
  for (let t = 0; t <= d.duration + 1e-9; t += step) ctx.fillText(`${t}`, xOf(t), H - 6);

  if (o.threshold) {
    ctx.setLineDash([4, 4]); ctx.strokeStyle = col.axis; ctx.beginPath();
    ctx.moveTo(x0, yOf(o.threshold.value)); ctx.lineTo(x1, yOf(o.threshold.value)); ctx.stroke(); ctx.setLineDash([]);
    ctx.textAlign = "right"; ctx.fillText(o.threshold.label, x1 - 4, yOf(o.threshold.value) - 4);
  }

  ctx.strokeStyle = col.line; ctx.lineWidth = 2; ctx.lineJoin = "round"; ctx.beginPath();
  // one point per pixel at most: keep the extremes of every pixel column
  const n = o.values.length, px = Math.max(1, Math.floor(x1 - x0));
  if (n > px * 2) {
    for (let i = 0; i < px; i++) {
      const a = Math.floor((i / px) * n), b = Math.max(a + 1, Math.floor(((i + 1) / px) * n));
      let mn = Infinity, mxv = -Infinity;
      for (let k = a; k < b; k++) { mn = Math.min(mn, o.values[k]); mxv = Math.max(mxv, o.values[k]); }
      const x = x0 + i;
      i ? ctx.lineTo(x, yOf(mn)) : ctx.moveTo(x, yOf(mn));
      ctx.lineTo(x, yOf(mxv));
    }
  } else {
    o.values.forEach((v, i) => { const x = xOf(d.traceTimes[i]), y = yOf(v); i ? ctx.lineTo(x, y) : ctx.moveTo(x, y); });
  }
  ctx.stroke();

  // cursor
  const ci = Math.min(n - 1, Math.max(0, nearest(d.traceTimes, cursorT)));
  ctx.strokeStyle = col.accent; ctx.lineWidth = 1.5;
  ctx.beginPath(); ctx.moveTo(xOf(cursorT), y0); ctx.lineTo(xOf(cursorT), y1); ctx.stroke();
  ctx.fillStyle = col.accent; ctx.beginPath(); ctx.arc(xOf(cursorT), yOf(o.values[ci]), 3.5, 0, Math.PI * 2); ctx.fill();
  return ci;
}

/** Index of the entry of a sorted array of times that is nearest to t. */
export function nearest(times: Float64Array, t: number): number {
  let lo = 0, hi = times.length - 1;
  while (lo < hi) { const mid = (lo + hi) >> 1; if (times[mid] < t) lo = mid + 1; else hi = mid; }
  return lo > 0 && Math.abs(times[lo - 1] - t) <= Math.abs(times[lo] - t) ? lo - 1 : lo;
}
