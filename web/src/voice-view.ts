// SPDX-License-Identifier: GPL-3.0-or-later
import { lf_shape_from_rd, lf_preview } from "./wasm-pkg/vt2umora_wasm.js";
import { buildSlider, fmtPitch, group, segmented, type Slider, type Spec, type View } from "./controls";
import { currentVoice, defaultVoice, setVoice, type VoiceDesign } from "./voice-store";
import { drawSpectrum, drawWave } from "./plots";

const SAMPLE_RATE = 48000;
const WAVE_POINTS = 256;

interface State { rd: number; ra: number; rk: number; rg: number; breath: number; asp: number; f0: number }
type Key = keyof State;
interface Row extends Spec { key: Key }
interface Group { title: string; hint?: () => string; rows: Row[] }

const GROUPS: Group[] = [
  { title: "LF声門波（参考プレビュー）", rows: [
    { key: "rd", name: "Rd", sub: "小さいほど張りのある声、大きいほど柔らかい声", min: 0.3, max: 2.7, step: 0.01, digits: 2 },
  ] },
  { title: "声門波の形", hint: () => (followsRd() ? "Rd に連動中" : "手動で調整中"), rows: [
    { key: "ra", name: "Ra", sub: "音響的な丸み・閉じ残し", min: 0.003, max: 0.2, step: 0.001, digits: 3 },
    { key: "rk", name: "Rk", sub: "立ち上がりと閉じの非対称性", min: 0.15, max: 0.8, step: 0.005, digits: 3 },
    { key: "rg", name: "Rg", sub: "開き始めの速さ(声門の共鳴比)", min: 0.5, max: 2.0, step: 0.005, digits: 3 },
  ] },
  { title: "息", rows: [
    { key: "breath", name: "Breath", sub: "肺の気圧", min: 0, max: 20, step: 0.1, digits: 1, unit: "cmH₂O" },
    { key: "asp", name: "Aspiration", sub: "息漏れノイズ", min: 0, max: 1, step: 0.01, digits: 2 },
  ] },
  { title: "ピッチ", rows: [
    { key: "f0", name: "F0", sub: "プレビューの基本周波数", min: 60, max: 600, step: 1, digits: 0, format: fmtPitch },
  ] },
];

const defaults = (): State => {
  const [ra, rk, rg] = lf_shape_from_rd(1.0);
  return { rd: 1.0, ra, rk, rg, breath: 8, asp: 0, f0: 120 };
};

// Set in createVoiceView: defaults() calls into Wasm, which is only usable after init().
let state!: State;
const sliders = new Map<Key, Slider>();
const hints: (() => void)[] = [];

function followsRd(): boolean {
  const [ra, rk, rg] = lf_shape_from_rd(state.rd);
  return Math.abs(ra - state.ra) < 1e-6 && Math.abs(rk - state.rk) < 1e-6 && Math.abs(rg - state.rg) < 1e-6;
}
function syncAll() {
  (Object.keys(state) as Key[]).forEach((k) => sliders.get(k)!.set(state[k]));
  hints.forEach((h) => h());
}
function applyRd() {
  const [ra, rk, rg] = lf_shape_from_rd(state.rd);
  state.ra = ra; state.rk = rk; state.rg = rg;
}

type VoiceKey = keyof VoiceDesign;
const VOICE_ROWS: (Spec & { key: VoiceKey })[] = [
  { key: "phonation", name: "発声", sub: "左ほど張りのある声（pressed）、右ほど息の多い柔らかい声（breathy）", min: -1, max: 1, step: 0.01, digits: 2 },
  { key: "aspirationDb", name: "息漏れ", sub: "声に混ざる息のノイズの強さ", min: -40, max: 0, step: 1, digits: 0, unit: "dB" },
  { key: "flutter", name: "揺らぎ", sub: "声帯振動のゆらぎ（大きいほど不安定で人間らしく／荒く）", min: 0, max: 100, step: 1, digits: 0, unit: "%" },
  { key: "doublePulsing", name: "かすれ", sub: "1周期おきに弱くなる二重パルス（がらがら・きしみ）", min: 0, max: 1, step: 0.01, digits: 2 },
  { key: "pulseSkewness", name: "パルスの歪み", sub: "声門パルスの左右の偏り", min: -0.5, max: 0.5, step: 0.01, digits: 2 },
];
const PRESETS: { id: string; label: string; example: string; voice: VoiceDesign }[] = [
  { id: "pressed", label: "張りのある声", example: "pressed・息少なめ", voice: { phonation: -0.8, aspirationDb: -25, flutter: 15, doublePulsing: 0.02, pulseSkewness: 0 } },
  { id: "modal", label: "標準", example: "modal（既定）", voice: defaultVoice() },
  { id: "breathy", label: "息の多い声", example: "breathy・息漏れ強め", voice: { phonation: 0.8, aspirationDb: -3, flutter: 35, doublePulsing: 0.05, pulseSkewness: 0 } },
  { id: "rough", label: "かすれた声", example: "揺らぎと二重パルス", voice: { phonation: 0.2, aspirationDb: -12, flutter: 80, doublePulsing: 0.45, pulseSkewness: 0.1 } },
];

export function createVoiceView(onChange: () => void): View {
  const el = document.getElementById("view-voice")!;
  const $ = (id: string) => document.getElementById(id)!;
  state = defaults();

  const host = $("controls");

  // The designed voice: this is what the scrub preview and the voicebank export synthesise.
  let voice = currentVoice();
  let presetId = PRESETS.find((p) => JSON.stringify(p.voice) === JSON.stringify(voice))?.id ?? "custom";
  const voiceSliders = new Map<VoiceKey, Slider>();
  const syncVoice = () => VOICE_ROWS.forEach((r) => voiceSliders.get(r.key)!.set(voice[r.key]));
  const applyVoice = () => { setVoice(voice); syncVoice(); };
  const vg = group("作る声（合成・書き出しに反映）");
  vg.hint.textContent = "スクラブで聴けます";
  const presetSeg = segmented(
    PRESETS.map((p) => ({ id: p.id, label: p.label, example: p.example })),
    () => presetId,
    (id) => { presetId = id; voice = { ...PRESETS.find((p) => p.id === id)!.voice }; applyVoice(); onChange(); },
    "声のプリセット",
  );
  vg.sec.appendChild(presetSeg.wrap);
  for (const r of VOICE_ROWS) {
    const slider = buildSlider(r, voice[r.key], (v) => {
      voice = { ...voice, [r.key]: v };
      presetId = "custom";
      presetSeg.paint();
      applyVoice();
      onChange();
    });
    voiceSliders.set(r.key, slider);
    vg.sec.appendChild(slider.row);
  }
  host.appendChild(vg.sec);

  for (const g of GROUPS) {
    const { sec, hint } = group(g.title);
    if (g.hint) { const h = g.hint; hints.push(() => { hint.textContent = h(); }); }
    for (const r of g.rows) {
      const s = buildSlider(r, state[r.key], (v) => {
        state[r.key] = v;
        if (r.key === "rd") applyRd();
        syncAll();
        onChange();
      });
      sliders.set(r.key, s);
      sec.appendChild(s.row);
    }
    host.appendChild(sec);
  }
  syncAll();
  $("fix").addEventListener("click", () => { applyRd(); syncAll(); onChange(); });

  const render = () => {
    if (el.hidden) return;
    const notice = $("notice");
    let pv;
    try {
      pv = lf_preview(state.f0, state.ra, state.rk, state.rg, state.breath, state.asp, SAMPLE_RATE, WAVE_POINTS);
    } catch {
      notice.hidden = false; // keep the last good drawing on screen
      return;
    }
    notice.hidden = true;
    const dflow = pv.dflow(), flow = pv.flow(), spectrumDb = pv.spectrum_db();
    const tilt = pv.tilt_db_per_oct, level = pv.tilt_level_1k_db, h1h2 = pv.h1_h2_db;
    const te = pv.te, tp = pv.tp, ta = pv.ta, voiced = pv.voiced, binHz = pv.bin_hz;
    pv.free();

    drawWave($("wave") as HTMLCanvasElement, { dflow: Float64Array.from(dflow), flow: Float64Array.from(flow), te, tp });
    drawSpectrum($("spec") as HTMLCanvasElement, { spectrumDb: Float64Array.from(spectrumDb), binHz, tiltDbPerOct: tilt, tiltLevel1kDb: level });

    const pct = (x: number) => `${(x * 100).toFixed(0)}%`;
    $("r-gain").innerHTML = voiced ? `Ee <b>−${Math.max(...dflow.map((v) => -v)).toFixed(2)}</b>` : "<b>声帯振動なし</b>(気圧がしきい値未満)";
    $("r-times").innerHTML = `Tp <b>${pct(tp)}</b> Te <b>${pct(te)}</b> Ta <b>${pct(ta)}</b>`;
    $("r-tilt").innerHTML = voiced ? `傾き <b>${tilt.toFixed(1)} dB/oct</b>` : "";
    $("r-h1h2").innerHTML = voiced ? `H1−H2 <b>${h1h2.toFixed(1)} dB</b>` : "";
  };

  return {
    id: "voice", title: "声質エディタ", subtitle: "作る声を決める（下のLF波形は参考プレビュー）", el, render,
    reset() {
      state = defaults(); syncAll();
      voice = defaultVoice(); presetId = "modal"; presetSeg.paint(); applyVoice();
    },
  };
}
