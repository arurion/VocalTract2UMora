// SPDX-License-Identifier: GPL-3.0-or-later
import { buildSlider, esc, group, segmented, type Slider, type View } from "./controls";
import { consonantModel, consonantsChanged } from "./consonant-store";
import { onSpeakerChange } from "./speaker-store";
import { closure_area_cm2 } from "./wasm-pkg/vt2umora_wasm.js";
import { drawShape, drawTriangle, pickVowel, type ShapeLayer, type TriangleVowel } from "./shape-plots";

/** What each articulation shape of the speaker file is used for in the Japanese morae. */
const NAMES: Record<string, { jp: string; used: string }> = {
  "ll-labial-closure": { jp: "両唇の閉鎖", used: "ぱ ば ま" },
  "ll-labial-fricative": { jp: "両唇の摩擦", used: "ふ ヴ" },
  "tt-alveolar-closure": { jp: "歯茎の閉鎖", used: "た だ な ら つ" },
  "tt-alveolar-fricative": { jp: "歯茎の摩擦", used: "さ ざ つ" },
  "tt-postalveolar-closure": { jp: "後部歯茎の閉鎖", used: "ち" },
  "tt-postalveolar-fricative": { jp: "後部歯茎の摩擦", used: "し じ ちゃ" },
  "tb-palatal-fricative": { jp: "硬口蓋の摩擦", used: "ひ" },
  "tb-velar-closure": { jp: "軟口蓋の閉鎖", used: "か が ん(ŋ)" },
  "ll-dental-fricative": { jp: "唇歯の摩擦", used: "音声では未使用" },
  "tt-dental-fricative": { jp: "舌先と歯の摩擦", used: "音声では未使用" },
  "tt-alveolar-lateral": { jp: "歯茎の側面", used: "音声では未使用" },
  "tt-postalveolar-lateral": { jp: "後部歯茎の側面", used: "音声では未使用" },
  "tb-uvular-fricative": { jp: "口蓋垂の摩擦", used: "音声では未使用" },
};
const PARAM_JP = ["舌骨の前後", "舌骨の上下", "あごの前後", "あごの開き", "唇の突き出し", "唇の開き", "軟口蓋の形", "軟口蓋の開き(鼻腔)", "舌体の前後", "舌体の上下", "舌先の前後", "舌先の上下", "舌端の前後", "舌端の上下", "舌根の前後", "舌根の上下", "舌の側縁(奥)", "舌の側縁(中)", "舌の側縁(先)"];
const PARAM_GROUPS: [string, number[]][] = [["あご・舌骨", [0, 1, 2, 3]], ["くちびる", [4, 5]], ["軟口蓋", [6, 7]], ["舌", [8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18]]];
const VOWELS = [{ id: "a", label: "あ" }, { id: "i", label: "い" }, { id: "u", label: "う" }, { id: "e", label: "え" }, { id: "o", label: "お" }];
type Mode = "target" | "a" | "i" | "u";
const WHICH: Record<Exclude<Mode, "target">, number> = { a: 0, i: 1, u: 2 };
const FORMAT = "vt2umora-consonants";

const fix = (v: number, n: number) => v.toFixed(n);

export function createConsonantView(): View {
  const el = document.getElementById("view-consonant")!;
  const $ = (id: string) => document.getElementById(id)!;
  let model = consonantModel();
  const n = model.consonant_count;
  const names = Array.from({ length: n }, (_, i) => model.consonant_name(i));
  const paramNames = Array.from({ length: model.param_count }, (_, j) => model.param_name(j));
  // consonants that the Japanese morae use come first
  const order = names.map((_, i) => i).sort((a, b) => Number(NAMES[names[a]]?.used === "音声では未使用") - Number(NAMES[names[b]]?.used === "音声では未使用") || a - b);
  const sel = { c: Math.max(0, names.indexOf("tb-velar-closure")), vowel: "i", mode: "target" as Mode };
  let cur: number[] = [];
  const closure = closure_area_cm2();

  const sag = $("c-sag") as HTMLCanvasElement;
  const tri = $("c-tri") as HTMLCanvasElement;
  const readTriangle = (): TriangleVowel[] => VOWELS.map((v) => {
    const c = model.coords(v.id);
    return { id: v.id, label: v.label, tongue: [c[0], c[1]], lips: [c[2], c[3]] };
  });
  let triVowels = readTriangle();

  // ---- controls ------------------------------------------------------------------------------
  const host = $("c-controls");

  const cg = group("子音");
  const picks = document.createElement("div");
  picks.className = "picks";
  const pickButtons = order.map((i) => {
    const b = document.createElement("button");
    b.type = "button"; b.className = "pick";
    const info = NAMES[names[i]] ?? { jp: names[i], used: "" };
    b.innerHTML = `<span class="p-name">${esc(info.jp)}<small>${esc(info.used)}</small></span><em class="badge"></em>`;
    b.addEventListener("click", () => { sel.c = i; load(); });
    picks.appendChild(b);
    return { b, i };
  });
  cg.sec.appendChild(picks);

  const vg = group("母音の文脈");
  const vseg = document.createElement("div");
  vseg.className = "seg"; vseg.setAttribute("role", "radiogroup"); vseg.setAttribute("aria-label", "後ろの母音");
  const vButtons = VOWELS.map((v) => {
    const b = document.createElement("button");
    b.type = "button"; b.setAttribute("role", "radio");
    b.innerHTML = `<span>${v.label}</span><small></small>`;
    b.addEventListener("click", () => { sel.vowel = v.id; load(); });
    vseg.appendChild(b);
    return { b, id: v.id };
  });
  vg.sec.appendChild(vseg);

  const mg = group("編集する形");
  const modeSeg = segmented<Mode>(
    [{ id: "target", label: "この文脈の形", example: "補間 or 上書き" }, { id: "a", label: "基準 /aCa/", example: "あの文脈" }, { id: "i", label: "基準 /iCi/", example: "いの文脈" }, { id: "u", label: "基準 /uCu/", example: "うの文脈" }],
    () => sel.mode, (v) => { sel.mode = v; load(); }, "編集する形",
  );
  const modeNote = document.createElement("p");
  modeNote.className = "status";
  const resetBtn = document.createElement("button");
  resetBtn.type = "button"; resetBtn.className = "btn";
  resetBtn.addEventListener("click", () => {
    if (sel.mode === "target") model.clear_override(sel.c, sel.vowel); else model.reset_proto(sel.c, WHICH[sel.mode]);
    consonantsChanged(); load();
  });
  mg.sec.append(modeSeg.wrap, modeNote, resetBtn);

  const pg = group("形の数値");
  const sliders: Slider[] = [];
  for (const [title, idx] of PARAM_GROUPS) {
    const h = document.createElement("h3");
    h.className = "sub"; h.textContent = title;
    pg.sec.appendChild(h);
    for (const j of idx) {
      const min = model.param_min(j), max = model.param_max(j);
      const s = buildSlider(
        { name: PARAM_JP[j] ?? paramNames[j], sub: `${paramNames[j]}`, min, max, step: (max - min) / 500, digits: 2, unit: model.param_unit(j) },
        0, (v) => { cur[j] = v; apply(); },
      );
      sliders[j] = s;
      pg.sec.appendChild(s.row);
    }
  }

  const sg = group("保存");
  const saveRow = document.createElement("div");
  saveRow.className = "btn-row";
  const exportBtn = document.createElement("button");
  exportBtn.type = "button"; exportBtn.className = "btn"; exportBtn.textContent = "JSON に書き出す";
  const importBtn = document.createElement("button");
  importBtn.type = "button"; importBtn.className = "btn"; importBtn.textContent = "JSON を読み込む";
  const wipeBtn = document.createElement("button");
  wipeBtn.type = "button"; wipeBtn.className = "btn"; wipeBtn.textContent = "すべて初期値に戻す";
  saveRow.append(exportBtn, importBtn, wipeBtn);
  const saveNote = document.createElement("p");
  saveNote.className = "status"; saveNote.setAttribute("role", "status");
  const picker = document.createElement("input");
  picker.type = "file"; picker.accept = ".json,application/json"; picker.hidden = true;
  sg.sec.append(saveRow, saveNote, picker);
  host.append(cg.sec, vg.sec, mg.sec, pg.sec, sg.sec);

  const say = (msg: string, error = false) => { saveNote.textContent = msg; saveNote.classList.toggle("is-error", error); };

  // ---- the model <-> the screen ----------------------------------------------------------------
  const layerOf = (params: ArrayLike<number>): { layer: ShapeLayer; area: number; gap: number } => {
    const v = model.view(Float64Array.from(params));
    const out = { layer: { tongue: v.tongue(), upper: v.upper(), lower: v.lower(), contact: v.contact() }, area: v.min_area, gap: v.gap };
    v.free();
    return out;
  };

  function paintLists() {
    pickButtons.forEach(({ b, i }) => {
      b.setAttribute("aria-pressed", String(i === sel.c));
      const k = model.edit_count(i);
      (b.querySelector(".badge") as HTMLElement).textContent = k ? `編集 ${k}` : "";
    });
    vButtons.forEach(({ b, id }) => {
      b.setAttribute("aria-checked", String(id === sel.vowel));
      (b.querySelector("small") as HTMLElement).textContent = model.is_override(sel.c, id) ? "上書き" : "補間";
    });
    modeSeg.paint();
  }

  function paintNote() {
    if (sel.mode === "target") {
      const o = model.is_override(sel.c, sel.vowel);
      modeNote.textContent = o
        ? "手動の形で上書きしています(この子音 × この母音だけ)。"
        : "3 つの基準形状を母音三角形の位置で混ぜた形です。数値を動かすと、この文脈だけ上書きされます。";
      resetBtn.textContent = "補間に戻す"; resetBtn.disabled = !o;
    } else {
      const e = model.proto_is_edited(sel.c, WHICH[sel.mode]);
      modeNote.textContent = e ? "基準形状を編集済みです。補間された形すべてに効きます。" : "基準形状は初期値のままです。変えると、補間された形すべてに効きます。";
      resetBtn.textContent = "初期値に戻す"; resetBtn.disabled = !e;
    }
  }

  function paintShape() {
    const main = layerOf(cur);
    const protos: Mode[] = ["a", "i", "u"];
    const refLabel: Record<string, string> = { a: "基準あ", i: "基準い", u: "基準う" };
    const refs = protos.filter((m) => m !== sel.mode).map((m) => ({ layer: layerOf(model.proto(sel.c, WHICH[m as Exclude<Mode, "target">])).layer, label: refLabel[m] }));
    drawShape(sag, main.layer, refs);
    drawTriangle(tri, triVowels, sel.vowel);
    const info = NAMES[names[sel.c]]?.jp ?? names[sel.c];
    $("c-title").textContent = sel.mode === "target" ? `${info} · ${VOWELS.find((v) => v.id === sel.vowel)!.label}の文脈` : `${info} · 基準 /${sel.mode}C${sel.mode}/`;
    $("c-r-area").textContent = `${fix(main.area, 3)} cm²${main.area < closure ? " 閉鎖" : ""}`;
    $("c-r-gap").textContent = `${fix(main.gap, 2)} cm`;
    $("c-r-contact").textContent = `${main.layer.contact.length} 点`;
    const t = model.coords(sel.vowel);
    $("c-coords").textContent = `舌 (${fix(t[0], 2)}, ${fix(t[1], 2)}) · 唇 (${fix(t[2], 2)}, ${fix(t[3], 2)})`;
  }

  /** Reads the thing being edited from the model into the sliders and redraws everything. */
  function load() {
    cur = Array.from(sel.mode === "target" ? model.target(sel.c, sel.vowel) : model.proto(sel.c, WHICH[sel.mode]));
    sliders.forEach((s, j) => s.set(cur[j]));
    paintLists(); paintNote(); paintShape();
  }

  /** A slider moved: write it to the model (an override, or the reference shape). */
  function apply() {
    const v = Float64Array.from(cur);
    if (sel.mode === "target") model.set_override(sel.c, sel.vowel, v); else model.set_proto(sel.c, WHICH[sel.mode], v);
    consonantsChanged();
    paintLists(); paintNote(); paintShape();
  }

  tri.addEventListener("click", (e) => {
    const r = tri.getBoundingClientRect();
    const id = pickVowel(tri, triVowels, e.clientX - r.left, e.clientY - r.top);
    if (id) { sel.vowel = id; load(); }
  });

  // ---- save / load -----------------------------------------------------------------------------
  function toJson(): string {
    const refs: Record<string, Record<string, number[]>> = {};
    const overrides: { consonant: string; vowel: string; params: number[] }[] = [];
    for (const line of model.state_text().split("\n")) {
      const f = line.trim().split(/\s+/);
      if (f.length < 4) continue;
      const vals = f.slice(3).map(Number);
      if (f[0] === "proto") (refs[f[1]] ??= {})[f[2]] = vals;
      else if (f[0] === "override") overrides.push({ consonant: f[1], vowel: f[2], params: vals });
    }
    return JSON.stringify({ format: FORMAT, version: 1, params: paramNames, references: refs, overrides }, null, 2);
  }

  /** The editor's text format from a JSON file (the model checks consonants and numbers). */
  function fromJson(src: string): string {
    let o: unknown;
    try { o = JSON.parse(src); } catch { throw new Error("JSON として読めません"); }
    const r = o as { format?: string; params?: string[]; references?: Record<string, Record<string, number[]>>; overrides?: { consonant: string; vowel: string; params: number[] }[] };
    if (!r || r.format !== FORMAT) throw new Error("子音エディタのファイルではありません");
    if (r.params && (r.params.length !== paramNames.length || r.params.some((p, j) => p !== paramNames[j]))) throw new Error("パラメータの並びが、この話者と違います");
    const lines: string[] = [];
    const nums = (a: unknown) => { if (!Array.isArray(a)) throw new Error("数値の並びがありません"); return a.join(" "); };
    for (const [c, shapes] of Object.entries(r.references ?? {})) for (const [w, p] of Object.entries(shapes)) lines.push(`proto ${c} ${w} ${nums(p)}`);
    for (const ov of r.overrides ?? []) lines.push(`override ${ov.consonant} ${ov.vowel} ${nums(ov.params)}`);
    return lines.join("\n");
  }

  exportBtn.addEventListener("click", () => {
    const url = URL.createObjectURL(new Blob([toJson()], { type: "application/json" }));
    const a = document.createElement("a");
    a.href = url; a.download = "consonants.json"; document.body.appendChild(a); a.click(); a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    say(`書き出しました(編集した基準形状と上書きだけを含みます)`);
  });
  importBtn.addEventListener("click", () => picker.click());
  picker.addEventListener("change", async () => {
    const f = picker.files?.[0]; picker.value = "";
    if (!f) return;
    try {
      model.apply_state_text(fromJson(await f.text()));
      consonantsChanged(); load();
      say(`${f.name} を読み込みました`);
    } catch (e) {
      say(String(e instanceof Error ? e.message : e), true);
    }
  });
  wipeBtn.addEventListener("click", () => { model.reset_all(); consonantsChanged(); load(); say("すべて初期値に戻しました"); });

  load();

  // A new speaker file replaces the model in the store and frees the old one, so the handle held
  // here would be dangling: read the new model and the vowel triangle again. (The store's own
  // listener is registered first, so the new model exists when this runs.)
  onSpeakerChange(() => {
    model = consonantModel();
    triVowels = readTriangle();
    load();
  });

  return {
    id: "consonant", title: "子音音素エディタ", subtitle: "基準形状を母音三角形で補間して子音の形をつくる", el,
    render() { paintShape(); },
    reset() { model.reset_all(); consonantsChanged(); load(); say(""); },
  };
}
