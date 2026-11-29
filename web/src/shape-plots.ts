// SPDX-License-Identifier: GPL-3.0-or-later
// Canvas drawing of the consonant editor: one vocal tract shape and the vowel triangle.
import { colors, fitCanvas, FONT } from "./plots";

export interface ShapeLayer {
  tongue: Float64Array;
  upper: Float64Array;
  lower: Float64Array;
  contact: Uint32Array;
}

/** Fixed window of the sagittal section (cm), so that the picture does not jump while editing. */
export const SECTION_BOUNDS: [number, number, number, number] = [-3.8, -8.8, 7.0, 2.0];

function line(ctx: CanvasRenderingContext2D, pts: Float64Array, xy: (x: number, y: number) => [number, number]) {
  ctx.beginPath();
  for (let i = 0; i < pts.length; i += 2) { const [x, y] = xy(pts[i], pts[i + 1]); i ? ctx.lineTo(x, y) : ctx.moveTo(x, y); }
  ctx.stroke();
}

/** The shape being edited (bold, with the touching points glowing) over the other reference
 * shapes as thin dashed tongue lines, each named at its tip. */
export function drawShape(c: HTMLCanvasElement, main: ShapeLayer, refs: { layer: ShapeLayer; label: string }[]): void {
  const ctx = fitCanvas(c);
  const col = colors();
  const W = c.clientWidth, H = c.clientHeight;
  ctx.clearRect(0, 0, W, H);
  const [x0, y0, x1, y1] = SECTION_BOUNDS;
  const m = 14;
  const s = Math.min((W - 2 * m) / (x1 - x0), (H - 2 * m - 14) / (y1 - y0));
  const ox = (W - (x1 - x0) * s) / 2, oy = m + (H - 2 * m - 14 - (y1 - y0) * s) / 2;
  const xy = (x: number, y: number): [number, number] => [ox + (x - x0) * s, oy + (y1 - y) * s];

  ctx.lineJoin = "round"; ctx.lineCap = "round";
  ctx.strokeStyle = col.soft; ctx.lineWidth = 3;
  line(ctx, main.upper, xy);
  line(ctx, main.lower, xy);

  ctx.font = FONT; ctx.textBaseline = "middle";
  for (const [ri, r] of refs.entries()) {
    ctx.setLineDash([4, 4]); ctx.strokeStyle = col.axis; ctx.lineWidth = 1.5; ctx.globalAlpha = 0.85;
    line(ctx, r.layer.tongue, xy);
    ctx.setLineDash([]); ctx.globalAlpha = 1;
    const n = r.layer.tongue.length;
    if (n >= 2) {
      const [tx, ty] = xy(r.layer.tongue[n - 2], r.layer.tongue[n - 1]);
      ctx.fillStyle = col.axis; ctx.textAlign = "left"; ctx.fillText(r.label, tx + 6, ty + (ri - (refs.length - 1) / 2) * 14);
    }
  }

  ctx.strokeStyle = col.line; ctx.lineWidth = 4;
  line(ctx, main.tongue, xy);
  ctx.save();
  ctx.fillStyle = col.accent; ctx.shadowColor = col.accent; ctx.shadowBlur = 14;
  for (const k of main.contact) {
    const [px, py] = xy(main.tongue[2 * k], main.tongue[2 * k + 1]);
    ctx.beginPath(); ctx.arc(px, py, 5, 0, Math.PI * 2); ctx.fill();
  }
  ctx.restore();

  ctx.fillStyle = col.axis; ctx.textBaseline = "alphabetic";
  ctx.textAlign = "left"; ctx.fillText("← のど", m, H - 4);
  ctx.textAlign = "right"; ctx.fillText("くちびる →", W - m, H - 4);
}

export interface TriangleVowel { id: string; label: string; tongue: [number, number]; lips: [number, number] }

const TRI = (W: number, H: number) => {
  const mx = 64, top = 34, bottom = 34;
  const a: [number, number] = [mx, H - bottom];
  const i: [number, number] = [W - mx, H - bottom];
  const u: [number, number] = [W / 2, top];
  return { a, i, u, at: (al: number, be: number): [number, number] => [a[0] + al * (i[0] - a[0]) + be * (u[0] - a[0]), a[1] + al * (i[1] - a[1]) + be * (u[1] - a[1])] };
};

/** The vowel triangle (corners /a/ /i/ /u/): where the Japanese vowels lie, and the position of
 * the context vowel for the tongue (dot) and the lips (square). */
export function drawTriangle(c: HTMLCanvasElement, vowels: TriangleVowel[], current: string): void {
  const ctx = fitCanvas(c);
  const col = colors();
  const W = c.clientWidth, H = c.clientHeight;
  ctx.clearRect(0, 0, W, H);
  const t = TRI(W, H);
  ctx.lineJoin = "round";
  ctx.beginPath(); ctx.moveTo(...t.a); ctx.lineTo(...t.i); ctx.lineTo(...t.u); ctx.closePath();
  ctx.fillStyle = col.guide; ctx.globalAlpha = 0.5; ctx.fill(); ctx.globalAlpha = 1;
  ctx.strokeStyle = col.soft; ctx.lineWidth = 2; ctx.stroke();

  // the corners are named outside the triangle
  ctx.font = FONT; ctx.fillStyle = col.axis; ctx.textAlign = "center"; ctx.textBaseline = "alphabetic";
  ctx.fillText("基準 /aCa/", t.a[0], t.a[1] + 20);
  ctx.fillText("基準 /iCi/", t.i[0], t.i[1] + 20);
  ctx.fillText("基準 /uCu/", t.u[0], t.u[1] - 12);

  // vowels at the same place (う and お for the tongue) share one label
  const spots = new Map<string, { x: number; y: number; labels: string[]; active: boolean }>();
  for (const v of vowels) {
    const [x, y] = t.at(...v.tongue);
    const key = `${x.toFixed(0)},${y.toFixed(0)}`;
    const e = spots.get(key) ?? { x, y, labels: [], active: false };
    e.labels.push(v.label); e.active ||= v.id === current;
    spots.set(key, e);
  }
  for (const e of spots.values()) {
    ctx.fillStyle = e.active ? col.accent : col.line;
    ctx.beginPath(); ctx.arc(e.x, e.y, e.active ? 6 : 4, 0, Math.PI * 2); ctx.fill();
    ctx.fillStyle = col.text; ctx.textAlign = "left"; ctx.textBaseline = "alphabetic";
    ctx.fillText(e.labels.join(" "), e.x + 9, e.y - 7);
  }
  const cur = vowels.find((v) => v.id === current);
  if (cur) {
    const [x, y] = t.at(...cur.lips);
    ctx.strokeStyle = col.accent; ctx.lineWidth = 2; ctx.strokeRect(x - 6, y - 6, 12, 12);
  }
}

/** The vowel whose dot (tongue position) is nearest to a click, within 18 px. */
export function pickVowel(c: HTMLCanvasElement, vowels: TriangleVowel[], px: number, py: number): string | null {
  const t = TRI(c.clientWidth, c.clientHeight);
  let best: string | null = null, bd = 18;
  for (const v of vowels) {
    const [x, y] = t.at(...v.tongue);
    const d = Math.hypot(x - px, y - py);
    if (d < bd) { bd = d; best = v.id; }
  }
  return best;
}
