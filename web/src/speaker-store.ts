// SPDX-License-Identifier: GPL-3.0-or-later
// Custom VocalTractLab .speaker XML file, shared across geometry, consonants, preview and export.

import { ConsonantModel, reference_geometry } from "./wasm-pkg/vt2umora_wasm.js";

const KEY = "vt2umora.speaker.v1";
const DEFAULT_NAME = "内蔵 JD3";

interface StoredSpeaker { name: string; xml: string }

let loaded = false;
let speakerName = DEFAULT_NAME;
let speakerXml = "";
const listeners = new Set<() => void>();

function ensureLoaded() {
  if (loaded) return;
  loaded = true;
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return;
    const parsed = JSON.parse(raw) as Partial<StoredSpeaker>;
    if (typeof parsed.xml === "string" && parsed.xml.trim()) {
      reference_geometry(parsed.xml);
      const m = new ConsonantModel(parsed.xml);
      m.free();
      speakerXml = parsed.xml;
      speakerName = typeof parsed.name === "string" && parsed.name.trim() ? parsed.name.trim() : "カスタム話者";
    }
  } catch {
    try { localStorage.removeItem(KEY); } catch { /* no storage */ }
    speakerXml = "";
    speakerName = DEFAULT_NAME;
  }
}

export function currentSpeakerXml(): string { ensureLoaded(); return speakerXml; }
export function currentSpeakerName(): string { ensureLoaded(); return speakerName; }
export function isCustomSpeaker(): boolean { ensureLoaded(); return speakerXml !== ""; }

export function setSpeakerFile(name: string, xml: string): void {
  const trimmed = xml.trim();
  if (!trimmed) throw new Error("空のファイルです。");
  reference_geometry(trimmed);
  const m = new ConsonantModel(trimmed);
  m.free();
  speakerXml = trimmed;
  speakerName = name.trim() || "カスタム話者";
  loaded = true;
  try { localStorage.setItem(KEY, JSON.stringify({ name: speakerName, xml: speakerXml })); } catch { /* quota */ }
  listeners.forEach((f) => f());
}

export function resetSpeakerFile(): void {
  speakerXml = "";
  speakerName = DEFAULT_NAME;
  loaded = true;
  try { localStorage.removeItem(KEY); } catch { /* no storage */ }
  listeners.forEach((f) => f());
}

export function onSpeakerChange(f: () => void): void { listeners.add(f); }
