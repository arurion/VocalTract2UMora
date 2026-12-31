// SPDX-License-Identifier: GPL-3.0-or-later
// The designed voice, shared by the voice editor, the scrub preview and the voicebank export.
// The defaults are the speaker file's modal voice, so an untouched voice sounds as before.

export interface VoiceDesign {
  /** -1 = pressed, 0 = modal, +1 = breathy. */
  phonation: number;
  /** Aspiration noise strength (dB), -40..0. */
  aspirationDb: number;
  /** Flutter (%), 0..100. */
  flutter: number;
  /** Diplophonia 0..1 (rough / creaky colour). */
  doublePulsing: number;
  /** Pulse skewness -0.5..0.5. */
  pulseSkewness: number;
}

export const defaultVoice = (): VoiceDesign => ({
  phonation: 0, aspirationDb: -10, flutter: 25, doublePulsing: 0.05, pulseSkewness: 0,
});

const KEY = "vt2umora.voice.v1";
let current: VoiceDesign | null = null;

const clamp = (v: unknown, lo: number, hi: number, fallback: number): number =>
  typeof v === "number" && Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : fallback;

export function currentVoice(): VoiceDesign {
  if (!current) {
    current = defaultVoice();
    try {
      const saved = localStorage.getItem(KEY);
      if (saved) {
        const o = JSON.parse(saved) as Partial<VoiceDesign>;
        const d = defaultVoice();
        current = {
          phonation: clamp(o.phonation, -1, 1, d.phonation),
          aspirationDb: clamp(o.aspirationDb, -40, 0, d.aspirationDb),
          flutter: clamp(o.flutter, 0, 100, d.flutter),
          doublePulsing: clamp(o.doublePulsing, 0, 1, d.doublePulsing),
          pulseSkewness: clamp(o.pulseSkewness, -0.5, 0.5, d.pulseSkewness),
        };
      }
    } catch { /* no storage */ }
  }
  return { ...current };
}

export function setVoice(v: VoiceDesign): void {
  current = { ...v };
  try { localStorage.setItem(KEY, JSON.stringify(v)); } catch { /* no storage */ }
}

/** What the workers need, in `BatchConfig.set_voice` argument order. */
export const voiceForSynth = (): [number, number, number, number, number] => {
  const v = currentVoice();
  return [v.phonation, v.aspirationDb, v.flutter, v.doublePulsing, v.pulseSkewness];
};
