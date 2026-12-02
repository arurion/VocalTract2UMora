// SPDX-License-Identifier: GPL-3.0-or-later
// The consonant editor's model, shared by the views. It lives on the main thread; its state (the
// edits as text) is handed to the workers that render, and kept in localStorage.
import { ConsonantModel } from "./wasm-pkg/vt2umora_wasm.js";
import { currentSpeakerXml, onSpeakerChange } from "./speaker-store";

const KEY = "vt2umora.consonants.v1";
let model: ConsonantModel | null = null;
const listeners = new Set<() => void>();

export function consonantModel(): ConsonantModel {
  if (!model) {
    model = new ConsonantModel(currentSpeakerXml());
    try {
      const saved = localStorage.getItem(KEY);
      if (saved) model.apply_state_text(saved);
    } catch {
      // unreadable or no storage: start from the speaker file's shapes
      try { localStorage.removeItem(KEY); } catch { /* no storage */ }
    }
  }
  return model;
}

/** The edits as text for the workers (empty: nothing was changed). */
export const consonantState = (): string => consonantModel().state_text();

/** Call after every change of the model: stores it and tells the listeners. */
export function consonantsChanged(): void {
  try {
    const t = consonantModel().state_text();
    if (t) localStorage.setItem(KEY, t); else localStorage.removeItem(KEY);
  } catch { /* no storage */ }
  listeners.forEach((f) => f());
}

export function onConsonantsChange(f: () => void): void { listeners.add(f); }

onSpeakerChange(() => {
  if (model) { model.free(); model = null; }
  consonantModel();
  listeners.forEach((f) => f());
});
