// SPDX-License-Identifier: GPL-3.0-or-later
import { buildSlider, fmtPitch, group, type Slider, type View } from "./controls";
import type { PreviewData, PreviewReply, PreviewRequest } from "./preview-types";
import { consonantState } from "./consonant-store";
import { currentSpeakerXml } from "./speaker-store";
import { speakerGeometryForSynth } from "./geometry-store";
import { voiceForSynth } from "./voice-store";
import { closedSpans, drawSagittal, drawSeries, movingMean, nearest } from "./scrub-plots";

/** Voiceless consonants, for checking closure and glottal timing: label, kana, what it is. */
const PRESETS: { kana: string; label: string }[] = [
  { kana: "か", label: "k 破裂" }, { kana: "た", label: "t 破裂" }, { kana: "ぱ", label: "p 破裂" },
  { kana: "さ", label: "s 摩擦" }, { kana: "しゃ", label: "sh 摩擦" }, { kana: "ふ", label: "f 摩擦" },
  { kana: "ち", label: "ch 破擦" }, { kana: "つ", label: "ts 破擦" }, { kana: "は", label: "h 摩擦" },
];

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
const fix = (v: number, n: number) => v.toFixed(n);

export function createScrubView(): View {
  const el = document.getElementById("view-scrub")!;
  const $ = (id: string) => document.getElementById(id)!;
  const st = { text: "_あかあ", f0: 120 };
  let data: PreviewData | null = null;
  let worker: Worker | null = null;
  let busy = false;
  let cursorT = 0;
  let spans: [number, number][] = [];
  /** Glottal opening averaged over 20 ms (about two vocal fold cycles). */
  let glottis: Float64Array = new Float64Array(0);

  const sag = $("s-sag") as HTMLCanvasElement;
  const gArea = $("s-area") as HTMLCanvasElement;
  const gGlot = $("s-glottis") as HTMLCanvasElement;
  const slider = $("s-slider") as HTMLInputElement;
  const band = $("s-band");
  const play = $("s-play") as HTMLButtonElement;

  // ---- controls ------------------------------------------------------------------------------
  const host = $("s-controls");
  const src = group("発声");
  const textRow = document.createElement("label");
  textRow.className = "row";
  textRow.innerHTML = '<span class="name"><span>録音リストの 1 行</span><small>_ は休符。子音の前後に母音を置くと見やすい</small></span>';
  const text = document.createElement("input");
  text.type = "text"; text.className = "field"; text.value = st.text; text.setAttribute("aria-label", "録音リストの 1 行");
  text.addEventListener("input", () => { st.text = text.value; });
  text.addEventListener("keydown", (e) => { if (e.key === "Enter") void run(); });
  textRow.appendChild(text);
  const presets = document.createElement("div");
  presets.className = "chips"; presets.setAttribute("role", "group"); presets.setAttribute("aria-label", "無声子音の例");
  for (const p of PRESETS) {
    const b = document.createElement("button");
    b.type = "button"; b.className = "chip";
    b.innerHTML = `<span>${esc(p.kana)}</span><small>${esc(p.label)}</small>`;
    b.addEventListener("click", () => { st.text = `_あ${p.kana}あ`; text.value = st.text; void run(); });
    presets.appendChild(b);
  }
  const f0: Slider = buildSlider({ name: "基本周波数", sub: "声の高さ", min: 65, max: 550, step: 1, digits: 0, format: fmtPitch }, st.f0, (v) => { st.f0 = v; });
  const go = document.createElement("button");
  go.type = "button"; go.className = "btn primary"; go.textContent = "生成して見る";
  go.addEventListener("click", () => void run());
  const status = document.createElement("p");
  status.className = "status"; status.setAttribute("role", "status");
  src.sec.append(textRow, presets, f0.row, go, status);

  const now = group("いまの値");
  const readout = document.createElement("div");
  readout.className = "values";
  const rows: [string, string][] = [["time", "時刻"], ["mora", "いまの音"], ["area", "最小断面積"], ["glottis", "声門の開き"], ["gap", "舌と口蓋の隙間"], ["contact", "舌の接触点"]];
  readout.innerHTML = rows.map(([k, n]) => `<div class="vrow"><span>${n}</span><b id="s-v-${k}">–</b></div>`).join("");
  now.sec.appendChild(readout);
  host.append(src.sec, now.sec);

  const say = (msg: string, error = false) => { status.textContent = msg; status.classList.toggle("is-error", error); };
  const val = (k: string, v: string) => { $(`s-v-${k}`).textContent = v; };

  // ---- drawing -------------------------------------------------------------------------------
  function paint() {
    if (!data) return;
    const d = data;
    const f = Math.min(d.frameTimes.length - 1, nearest(d.frameTimes, cursorT));
    drawSagittal(sag, d, f);
    const ci = drawSeries(gArea, d, { values: d.minArea, scale: "log", floor: 0.01, threshold: { value: d.closureArea, label: "閉鎖" }, spans }, cursorT);
    drawSeries(gGlot, d, { values: glottis, scale: "linear" }, cursorT);
    slider.value = String(Math.round((cursorT / d.duration) * 1000));
    slider.style.setProperty("--p", `${(cursorT / d.duration) * 100}%`);

    const m = d.morae.find((x) => cursorT >= x.start && cursorT < x.end);
    val("time", `${fix(cursorT, 3)} 秒`);
    val("mora", m ? `${m.label}${m.consonant ? `(${m.consonant})` : ""}${cursorT < m.consonantEnd ? " 子音部" : " 母音部"}` : "–");
    val("area", `${fix(d.minArea[ci], 3)} cm²${d.minArea[ci] < d.closureArea ? " 閉鎖" : ""}`);
    val("glottis", `${fix(glottis[ci], 3)} cm²${d.glottalAmp[ci] > 0.001 ? "" : " 声帯は振動していない"}`);
    val("gap", `${fix(d.gap[f], 2)} cm`);
    val("contact", `${d.contact[f].length} 点`);
  }

  function buildBand() {
    band.innerHTML = "";
    if (!data) return;
    for (const m of data.morae) {
      const b = document.createElement("button");
      b.type = "button"; b.className = "mora";
      b.style.left = `${(m.start / data.duration) * 100}%`;
      b.style.width = `${((m.end - m.start) / data.duration) * 100}%`;
      b.title = `${m.label} ${fix(m.start, 2)} 秒から`;
      const consPct = ((m.consonantEnd - m.start) / Math.max(1e-6, m.end - m.start)) * 100;
      b.innerHTML = `<i style="width:${consPct}%"></i><span>${esc(m.label)}${m.consonant ? `<small>${esc(m.consonant)}</small>` : ""}</span>`;
      b.addEventListener("click", () => { stop(); cursorT = m.start; paint(); });
      band.appendChild(b);
    }
  }

  // ---- playback ------------------------------------------------------------------------------
  let audio: AudioContext | null = null;
  let source: AudioBufferSourceNode | null = null;
  let startedAt = 0, startOffset = 0, raf = 0;

  function stop() {
    cancelAnimationFrame(raf);
    if (source) { source.onended = null; try { source.stop(); } catch { /* not started */ } source.disconnect(); source = null; }
    play.textContent = "再生";
  }
  function start() {
    if (!data) return;
    audio ??= new AudioContext();
    void audio.resume();
    const buf = audio.createBuffer(1, data.audio.length, data.sampleRate);
    buf.copyToChannel(data.audio as Float32Array<ArrayBuffer>, 0);
    source = audio.createBufferSource();
    source.buffer = buf; source.connect(audio.destination);
    startOffset = cursorT >= data.duration - 0.02 ? 0 : cursorT;
    startedAt = audio.currentTime;
    source.start(0, startOffset);
    source.onended = () => { if (source) { stop(); } };
    play.textContent = "停止";
    const tick = () => {
      if (!data || !source || !audio) return;
      cursorT = Math.min(data.duration, startOffset + (audio.currentTime - startedAt));
      paint();
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
  }
  play.addEventListener("click", () => { if (source) stop(); else start(); });
  slider.addEventListener("input", () => {
    if (!data) return;
    stop();
    cursorT = (Number(slider.value) / 1000) * data.duration;
    paint();
  });

  // ---- rendering in a worker -----------------------------------------------------------------
  function ensureWorker(): Worker {
    if (worker) return worker;
    worker = new Worker(new URL("./preview-worker.ts", import.meta.url), { type: "module" });
    return worker;
  }

  async function run() {
    if (busy) return;
    busy = true; stop();
    go.disabled = true; el.classList.add("is-busy");
    say("生成しています。2 秒の音声で数秒かかります。");
    const w = ensureWorker();
    try {
      const result = await new Promise<PreviewData>((resolve, reject) => {
        const onMsg = (e: MessageEvent<PreviewReply>) => {
          const m = e.data;
          if (m.type === "ready") return;
          w.removeEventListener("message", onMsg); w.removeEventListener("error", onErr);
          if (m.type === "done") resolve(m.data); else reject(new Error(m.message));
        };
        const onErr = (ev: ErrorEvent) => { w.removeEventListener("message", onMsg); w.removeEventListener("error", onErr); worker = null; reject(new Error(ev.message || "ワーカーが停止しました")); };
        w.addEventListener("message", onMsg); w.addEventListener("error", onErr);
        const req: PreviewRequest = { type: "run", text: st.text, f0Hz: st.f0, speaker: currentSpeakerXml(), consonants: consonantState(), speakerGeometry: speakerGeometryForSynth(), voice: voiceForSynth() };
        w.postMessage(req);
      });
      data = result;
      spans = closedSpans(result);
      glottis = movingMean(result.glottalArea, result.traceTimes, 0.02);
      cursorT = result.morae.length > 1 ? result.morae[1].start : 0;
      buildBand();
      $("s-empty").hidden = true; $("s-plots").hidden = false;
      const closures = spans.length;
      say(`${result.morae.length} 音 · ${fix(result.duration, 2)} 秒 · 閉鎖 ${closures} 回 · ${result.frameTimes.length} コマ`);
      requestAnimationFrame(paint);
    } catch (e) {
      say(String(e instanceof Error ? e.message : e), true);
    } finally {
      busy = false; go.disabled = false; el.classList.remove("is-busy");
    }
  }

  return {
    id: "scrub", title: "スクラブ・プレビュー", subtitle: "子音の閉鎖と声門の開きを、時間を動かしながら確かめる", el,
    render() { paint(); },
    reset() {
      if (busy) return;
      stop(); st.text = "_あかあ"; st.f0 = 120; text.value = st.text; f0.set(st.f0);
      data = null; $("s-empty").hidden = false; $("s-plots").hidden = true; say("");
      for (const k of ["time", "mora", "area", "glottis", "gap", "contact"]) val(k, "–");
    },
  };
}
