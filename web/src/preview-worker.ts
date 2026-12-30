// SPDX-License-Identifier: GPL-3.0-or-later
// Renders a line for the scrub view in a worker (it takes a few seconds).
import init, { BatchConfig, Engine, closure_area_cm2 } from "./wasm-pkg/vt2umora_wasm.js";
import type { PreviewData, PreviewReply, PreviewRequest } from "./preview-types";

const ctx = self as unknown as Worker;
const post = (m: PreviewReply, transfer: Transferable[] = []) => ctx.postMessage(m, transfer);

let engine: Engine | null = null;
let loadedSpeaker = "";
const ready = init().then(() => { engine = new Engine(""); post({ type: "ready" }); });

function run(req: PreviewRequest) {
  if (!engine || req.speaker !== loadedSpeaker) {
    engine?.free();
    engine = new Engine(req.speaker);
    loadedSpeaker = req.speaker;
  }
  engine.apply_consonant_state(req.consonants);
  const cfg = new BatchConfig("single");
  try {
    cfg.set_f0_hz(req.f0Hz);
    if (req.speakerGeometry) cfg.set_speaker_geometry(...req.speakerGeometry);
    cfg.set_voice(...req.voice);
    const p = engine!.preview(req.text, cfg);
    try {
      const n = p.frame_count;
      const b = p.bounds();
      const data: PreviewData = {
        sampleRate: p.sample_rate,
        duration: p.duration_s,
        audio: p.audio(),
        frameTimes: p.frame_times(),
        tongue: [], upper: [], lower: [], contact: [],
        gap: new Float64Array(n),
        bounds: [b[0], b[1], b[2], b[3]],
        traceTimes: p.trace_times(),
        minArea: p.trace_min_area(),
        glottalArea: p.trace_glottal_area(),
        glottalAmp: p.trace_glottal_amplitude(),
        morae: [],
        closureArea: closure_area_cm2(),
      };
      for (let i = 0; i < n; i++) {
        data.tongue.push(p.frame_tongue(i));
        data.upper.push(p.frame_upper(i));
        data.lower.push(p.frame_lower(i));
        data.contact.push(p.frame_contact(i));
        data.gap[i] = p.frame_gap(i);
      }
      for (let k = 0; k < p.mora_count; k++) {
        data.morae.push({ label: p.mora_label(k), consonant: p.mora_consonant(k), start: p.mora_start(k), consonantEnd: p.mora_consonant_end(k), end: p.mora_end(k) });
      }
      const buffers: ArrayBufferLike[] = [data.audio.buffer, data.frameTimes.buffer, data.gap.buffer, data.traceTimes.buffer, data.minArea.buffer, data.glottalArea.buffer, data.glottalAmp.buffer];
      for (const list of [data.tongue, data.upper, data.lower, data.contact]) for (const a of list) buffers.push(a.buffer);
      post({ type: "done", data }, buffers as Transferable[]);
    } finally {
      p.free();
    }
  } finally {
    cfg.free();
  }
}

ctx.onmessage = (e: MessageEvent<PreviewRequest>) => {
  ready.then(() => {
    try { run(e.data); } catch (err) { post({ type: "fail", message: err instanceof Error ? err.message : String(err) }); }
  }).catch((err) => post({ type: "fail", message: String(err instanceof Error ? err.message : err) }));
};
