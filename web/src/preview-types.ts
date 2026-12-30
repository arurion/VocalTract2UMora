// SPDX-License-Identifier: GPL-3.0-or-later
// A line rendered for the scrub view, as plain typed arrays (so it can cross a worker boundary).

export interface PreviewMora {
  label: string;
  /** Consonant as realised (a moraic ん shows as n, m, ng or N). Empty for a vowel. */
  consonant: string;
  start: number;
  consonantEnd: number;
  end: number;
}

export interface PreviewData {
  sampleRate: number;
  duration: number;
  audio: Float32Array;
  frameTimes: Float64Array;
  /** Contours of every frame: x0, y0, x1, y1, ... in cm. */
  tongue: Float64Array[];
  upper: Float64Array[];
  lower: Float64Array[];
  /** Indices into `tongue` of the points that touch the palate or the teeth. */
  contact: Uint32Array[];
  /** Smallest distance between the tongue and the upper outline (cm). */
  gap: Float64Array;
  /** [min x, min y, max x, max y] over all contours (cm). */
  bounds: [number, number, number, number];
  traceTimes: Float64Array;
  minArea: Float64Array;
  glottalArea: Float64Array;
  glottalAmp: Float64Array;
  morae: PreviewMora[];
  /** Cross-section below which the tract counts as closed (cm^2). */
  closureArea: number;
}

export interface PreviewRequest { type: "run"; text: string; f0Hz: number; speaker: string; consonants: string; speakerGeometry: [number, number, number] | null; voice: [number, number, number, number, number] }
export type PreviewReply =
  | { type: "ready" }
  | { type: "done"; data: PreviewData }
  | { type: "fail"; message: string };
