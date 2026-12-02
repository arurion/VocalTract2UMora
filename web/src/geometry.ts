// SPDX-License-Identifier: GPL-3.0-or-later
// Speaker geometry: data model, limits and JSON import/export.
// Limits mirror crates/core/src/geometry.rs.

export const SCHEMA = "vt2umora.speaker-geometry";
export const VERSION = 1;

export const LIMITS = {
  tractLengthCm: { min: 8, max: 22 },
  oralRatio: { min: 0.25, max: 0.75 },
  nasalVolumeScale: { min: 0.3, max: 2.5 },
} as const;

export interface Geometry {
  name: string;
  tractLengthCm: number;
  oralRatio: number;
  nasalVolumeScale: number;
}

import { reference_geometry } from "./wasm-pkg/vt2umora_wasm.js";
import { currentSpeakerXml } from "./speaker-store";

let reference: Geometry | null = null;

export function resetReferenceGeometry(): void { reference = null; }

/** The geometry of the speaker file itself (measured from its neutral vocal tract). A
 * geometry equal to this leaves the voice unchanged. Needs the Wasm module to be ready. */
export function referenceGeometry(): Geometry {
  if (!reference) {
    const [len, ratio, nasal] = reference_geometry(currentSpeakerXml());
    reference = { name: "この話者のまま", tractLengthCm: len, oralRatio: ratio, nasalVolumeScale: nasal };
  }
  return { ...reference };
}

/** Rough values for typical speakers (the oral share and the nose stay as in the speaker file). */
export function presets(): { label: string; value: Geometry }[] {
  const r = referenceGeometry();
  const make = (name: string, len: number): { label: string; value: Geometry } => ({ label: name, value: { ...r, name, tractLengthCm: len } });
  return [{ label: "話者のまま", value: r }, make("成人男性", 17.5), make("成人女性", 14.8), make("子ども", 11.5)];
}

export const defaultGeometry = (): Geometry => referenceGeometry();

/** The geometry for the synthesizer: `[length, oral share, nasal scale]`, or null when it equals
 * the speaker file's own (nothing to re-scale). */
export function synthGeometry(g: Geometry): [number, number, number] | null {
  const r = referenceGeometry();
  const same = Math.abs(g.tractLengthCm - r.tractLengthCm) < 1e-6 && Math.abs(g.oralRatio - r.oralRatio) < 1e-6 && Math.abs(g.nasalVolumeScale - r.nasalVolumeScale) < 1e-6;
  return same ? null : [g.tractLengthCm, g.oralRatio, g.nasalVolumeScale];
}

export function toJson(g: Geometry): string {
  return JSON.stringify(
    { schema: SCHEMA, version: VERSION, name: g.name, tractLengthCm: g.tractLengthCm, oralRatio: g.oralRatio, nasalVolumeScale: g.nasalVolumeScale },
    null, 2,
  ) + "\n";
}

export type ParseResult = { ok: true; value: Geometry } | { ok: false; error: string };

export function parseGeometry(text: string): ParseResult {
  let raw: unknown;
  try { raw = JSON.parse(text); } catch { return { ok: false, error: "JSON として読み込めません。" }; }
  if (typeof raw !== "object" || raw === null) return { ok: false, error: "JSON の形式が違います。" };
  const o = raw as Record<string, unknown>;
  if (o.schema !== SCHEMA) return { ok: false, error: "話者ジオメトリのファイルではありません。" };
  if (o.version !== VERSION) return { ok: false, error: `未対応のバージョンです (${String(o.version)})。` };

  const num = (key: keyof typeof LIMITS): number | string => {
    const v = o[key];
    const { min, max } = LIMITS[key];
    if (typeof v !== "number" || !Number.isFinite(v)) return `${key} が数値ではありません。`;
    if (v < min || v > max) return `${key} は ${min}〜${max} の範囲で指定してください。`;
    return v;
  };
  const len = num("tractLengthCm"), ratio = num("oralRatio"), nasal = num("nasalVolumeScale");
  for (const v of [len, ratio, nasal]) if (typeof v === "string") return { ok: false, error: v };
  const name = typeof o.name === "string" && o.name.trim() ? o.name.trim().slice(0, 40) : "無題";
  return { ok: true, value: { name, tractLengthCm: len as number, oralRatio: ratio as number, nasalVolumeScale: nasal as number } };
}

export function downloadJson(g: Geometry): void {
  const blob = new Blob([toJson(g)], { type: "application/json" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  const safe = g.name.replace(/[^\p{L}\p{N}_-]+/gu, "_") || "speaker";
  a.download = `${safe}.speaker.json`;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
