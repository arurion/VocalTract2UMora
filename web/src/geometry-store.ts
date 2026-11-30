// SPDX-License-Identifier: GPL-3.0-or-later
// The speaker geometry chosen in the skeleton editor, shared with the views that render.
import { defaultGeometry, parseGeometry, synthGeometry, toJson, type Geometry } from "./geometry";

const KEY = "vt2umora.geometry.v1";
let current: Geometry | null = null;

export function currentGeometry(): Geometry {
  if (!current) {
    current = defaultGeometry();
    try {
      const saved = localStorage.getItem(KEY);
      const res = saved ? parseGeometry(saved) : null;
      if (res?.ok) current = res.value;
    } catch { /* no storage */ }
  }
  return { ...current };
}

export function setGeometry(g: Geometry): void {
  current = { ...g };
  try { localStorage.setItem(KEY, toJson(g)); } catch { /* no storage */ }
}

/** What the workers need: `[length, oral share, nasal scale]` or null for the speaker file's own. */
export const speakerGeometryForSynth = (): [number, number, number] | null => synthGeometry(currentGeometry());
