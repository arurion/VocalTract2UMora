// SPDX-License-Identifier: GPL-3.0-or-later
import { geometry_info } from "./wasm-pkg/vt2umora_wasm.js";
import { buildSlider, group, type Slider, type View } from "./controls";
import { LIMITS, defaultGeometry, downloadJson, parseGeometry, presets, referenceGeometry, resetReferenceGeometry, synthGeometry, type Geometry } from "./geometry";
import { currentSpeakerName, isCustomSpeaker, resetSpeakerFile, setSpeakerFile } from "./speaker-store";
import { currentGeometry, setGeometry } from "./geometry-store";
import { drawTract } from "./plots";

export function createGeometryView(onChange: () => void): View {
  const el = document.getElementById("view-geometry")!;
  const $ = (id: string) => document.getElementById(id)!;
  let g: Geometry = currentGeometry();
  const PRESET_NAMES = new Set(["この話者のまま", "成人男性", "成人女性", "子ども"]);
  const changed = () => { setGeometry(g); onChange(); };
  /** A slider moved: the values no longer belong to a preset, so the name says so. */
  const edited = () => { if (PRESET_NAMES.has(g.name)) { g.name = "カスタム"; nameInput.value = g.name; } changed(); };

  const sliders: Record<"len" | "ratio" | "nasal", Slider> = {} as never;
  const status = document.createElement("p");
  status.className = "status"; status.setAttribute("role", "status");
  const nameInput = document.createElement("input");

  const sync = () => {
    sliders.len.set(g.tractLengthCm);
    sliders.ratio.set(g.oralRatio);
    sliders.nasal.set(g.nasalVolumeScale);
    nameInput.value = g.name;
  };
  const say = (msg: string, error = false) => { status.textContent = msg; status.classList.toggle("is-error", error); };

  const host = $("g-controls");

  const shape = group("声道");
  sliders.len = buildSlider({ name: "声道長", sub: "声門から唇まで", ...LIMITS.tractLengthCm, step: 0.1, digits: 1, unit: "cm" }, g.tractLengthCm,
    (v) => { g.tractLengthCm = v; edited(); });
  sliders.ratio = buildSlider({ name: "口腔の割合", sub: "全長のうち口腔が占める割合(残りは咽頭)", ...LIMITS.oralRatio, step: 0.01, digits: 2 }, g.oralRatio,
    (v) => { g.oralRatio = v; edited(); });
  shape.sec.append(sliders.len.row, sliders.ratio.row);

  const nasal = group("鼻腔");
  sliders.nasal = buildSlider({ name: "鼻腔容積", sub: "基準を 1.0 とした倍率", ...LIMITS.nasalVolumeScale, step: 0.05, digits: 2, unit: "×" }, g.nasalVolumeScale,
    (v) => { g.nasalVolumeScale = v; edited(); });
  nasal.sec.append(sliders.nasal.row);

  const presetGroup = group("プリセット");
  presetGroup.hint.textContent = "目安の値";
  const list = presets();
  const prow = document.createElement("div");
  prow.className = "btn-row";
  for (const [idx, p] of list.entries()) {
    const b = document.createElement("button");
    b.type = "button"; b.className = "btn"; b.textContent = p.label;
    b.addEventListener("click", () => { g = { ...presets()[idx].value }; sync(); say(""); changed(); });
    prow.appendChild(b);
  }
  presetGroup.sec.appendChild(prow);

  const file = group("ファイル");
  file.hint.textContent = "JSON";
  const nameRow = document.createElement("label");
  nameRow.className = "row";
  nameRow.innerHTML = '<span class="name"><span>話者名</span><small>書き出すファイル名に使います</small></span>';
  nameInput.type = "text"; nameInput.className = "field"; nameInput.maxLength = 40; nameInput.value = g.name;
  nameInput.setAttribute("aria-label", "話者名");
  nameInput.addEventListener("input", () => { g.name = nameInput.value; });
  nameRow.appendChild(nameInput);

  const frow = document.createElement("div");
  frow.className = "btn-row";
  const exp = document.createElement("button");
  exp.type = "button"; exp.className = "btn"; exp.textContent = "書き出し";
  exp.addEventListener("click", () => { downloadJson({ ...g, name: g.name.trim() || "無題" }); say("書き出しました。"); });
  const imp = document.createElement("button");
  imp.type = "button"; imp.className = "btn"; imp.textContent = "読み込み";
  const picker = document.createElement("input");
  picker.type = "file"; picker.accept = ".json,application/json"; picker.hidden = true;
  imp.addEventListener("click", () => picker.click());
  picker.addEventListener("change", async () => {
    const f = picker.files?.[0];
    picker.value = "";
    if (!f) return;
    const res = parseGeometry(await f.text());
    if (!res.ok) { say(res.error, true); return; }
    g = res.value; sync(); say(`「${g.name}」を読み込みました。`); changed();
  });
  frow.append(exp, imp, picker);
  file.sec.append(nameRow, frow, status);

  const voice = group("声への反映");
  voice.hint.textContent = "スクラブと書き出し";
  const synthNote = document.createElement("p");
  synthNote.className = "status";
  voice.sec.appendChild(synthNote);

  const spkGroup = group("話者ファイル");
  const spkNote = document.createElement("p");
  spkNote.className = "status";
  const spkStatus = document.createElement("p");
  spkStatus.className = "status"; spkStatus.setAttribute("role", "status");
  const spkRow = document.createElement("div");
  spkRow.className = "btn-row";
  const spkLoad = document.createElement("button");
  spkLoad.type = "button"; spkLoad.className = "btn"; spkLoad.textContent = ".speaker を読み込む";
  const spkReset = document.createElement("button");
  spkReset.type = "button"; spkReset.className = "btn"; spkReset.textContent = "内蔵 JD3 に戻す";
  const spkPicker = document.createElement("input");
  spkPicker.id = "g-speaker-file";
  spkPicker.type = "file"; spkPicker.accept = ".speaker,.xml,text/xml,application/xml"; spkPicker.hidden = true;
  const paintSpeaker = () => {
    const ref = referenceGeometry();
    spkNote.textContent = `現在: ${currentSpeakerName()}(基準声道長 ${ref.tractLengthCm.toFixed(1)} cm)`;
    spkReset.disabled = !isCustomSpeaker();
  };
  spkLoad.addEventListener("click", () => spkPicker.click());
  spkPicker.addEventListener("change", async () => {
    const f = spkPicker.files?.[0]; spkPicker.value = "";
    if (!f) return;
    try {
      setSpeakerFile(f.name.replace(/\.speaker$/i, ""), await f.text());
      resetReferenceGeometry();
      g = defaultGeometry(); sync(); changed(); paintSpeaker();
      spkStatus.textContent = `${f.name} を読み込みました。`; spkStatus.classList.remove("is-error");
    } catch (e) {
      spkStatus.textContent = String(e instanceof Error ? e.message : e); spkStatus.classList.add("is-error");
    }
  });
  spkReset.addEventListener("click", () => {
    resetSpeakerFile();
    resetReferenceGeometry();
    g = defaultGeometry(); sync(); changed(); paintSpeaker();
    spkStatus.textContent = "内蔵 JD3 に戻しました。"; spkStatus.classList.remove("is-error");
  });
  spkRow.append(spkLoad, spkReset, spkPicker);
  spkGroup.sec.append(spkNote, spkRow, spkStatus);
  paintSpeaker();
  host.append(shape.sec, nasal.sec, presetGroup.sec, voice.sec, spkGroup.sec, file.sec);

  const render = () => {
    if (el.hidden) return;
    const [len, ratio, nas, oral, phar, f1, f2, f3] = geometry_info(g.tractLengthCm, g.oralRatio, g.nasalVolumeScale);
    drawTract($("tract") as HTMLCanvasElement, { lengthCm: len, oralRatio: ratio, nasalScale: nas });
    $("g-lens").innerHTML = `全長 <b>${len.toFixed(1)} cm</b> 咽頭 <b>${phar.toFixed(1)}</b> / 口腔 <b>${oral.toFixed(1)}</b>`;
    const sg = synthGeometry(g);
    const ref = referenceGeometry();
    synthNote.textContent = sg
      ? `声道長 ${sg[0].toFixed(1)} cm・口腔の割合 ${sg[1].toFixed(2)}・鼻腔 ${sg[2].toFixed(2)}× で合成します。断面図は話者ファイルの解剖のままです。`
      : `話者ファイル(${ref.tractLengthCm.toFixed(1)} cm)と同じなので、声は変わりません。`;
    $("g-formants").innerHTML = `一様管の共鳴 F1 <b>${f1.toFixed(0)}</b> F2 <b>${f2.toFixed(0)}</b> F3 <b>${f3.toFixed(0)} Hz</b>`;
  };

  return {
    id: "geometry", title: "骨格エディタ", subtitle: "話者の声道の大きさと比率を決める", el, render,
    reset() { g = defaultGeometry(); sync(); say(""); setGeometry(g); },
  };
}
