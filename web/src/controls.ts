// SPDX-License-Identifier: GPL-3.0-or-later
// Shared slider row used by every editor view.

export interface Spec {
  name: string;
  sub: string;
  min: number; max: number; step: number; digits: number; unit?: string;
  format?: (v: number) => string;
}

export interface Slider {
  row: HTMLElement;
  set(v: number): void;
}

const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/** Formats a fundamental frequency in Hz with its nearest equal-tempered UTAU note name. */
export function fmtPitch(hz: number): string {
  const midi = Math.round(69 + 12 * Math.log2(Math.max(1, hz) / 440));
  const name = NOTE_NAMES[((midi % 12) + 12) % 12];
  const oct = Math.floor(midi / 12) - 1;
  return `${hz.toFixed(0)} Hz (${name}${oct})`;
}

export const fmt = (spec: Spec, v: number) => spec.format ? spec.format(v) : `${v.toFixed(spec.digits)}${spec.unit ? " " + spec.unit : ""}`;

export function buildSlider(spec: Spec, initial: number, onInput: (v: number) => void): Slider {
  const row = document.createElement("label");
  row.className = "row";
  row.innerHTML = `<span class="name"><span>${spec.name}</span><small>${spec.sub}</small></span><span class="val"></span>`;
  const val = row.querySelector(".val") as HTMLElement;
  const input = document.createElement("input");
  input.type = "range";
  input.min = String(spec.min); input.max = String(spec.max); input.step = String(spec.step);
  input.setAttribute("aria-label", `${spec.name} ${spec.sub}`);
  row.appendChild(input);

  const set = (v: number) => {
    input.value = String(v);
    const p = ((v - spec.min) / (spec.max - spec.min)) * 100;
    input.style.setProperty("--p", `${Math.max(0, Math.min(100, p))}%`);
    val.textContent = fmt(spec, v);
  };
  input.addEventListener("input", () => { const v = Number(input.value); set(v); onInput(v); });
  set(initial);
  return { row, set };
}

export function group(title: string): { sec: HTMLElement; hint: HTMLElement } {
  const sec = document.createElement("section");
  sec.className = "group";
  const h = document.createElement("h2");
  h.textContent = title;
  const hint = document.createElement("small");
  h.appendChild(hint);
  sec.appendChild(h);
  return { sec, hint };
}

export interface View {
  id: string;
  title: string;
  subtitle: string;
  el: HTMLElement;
  /** Draws the view (called when shown and whenever the layout changes). */
  render(): void;
  reset(): void;
}

export const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);

/** A row of mutually exclusive choices (radio group): label with a small example line under it. */
export function segmented<T extends string>(
  items: { id: T; label: string; example: string }[], get: () => T, set: (v: T) => void, aria: string,
): { wrap: HTMLElement; paint: () => void } {
  const wrap = document.createElement("div");
  wrap.className = "seg"; wrap.setAttribute("role", "radiogroup"); wrap.setAttribute("aria-label", aria);
  const buttons = items.map((it) => {
    const b = document.createElement("button");
    b.type = "button"; b.setAttribute("role", "radio");
    b.innerHTML = `<span>${esc(it.label)}</span><small>${esc(it.example)}</small>`;
    b.addEventListener("click", () => { set(it.id); paint(); });
    wrap.appendChild(b);
    return { b, id: it.id };
  });
  const paint = () => buttons.forEach(({ b, id }) => b.setAttribute("aria-checked", String(id === get())));
  paint();
  return { wrap, paint };
}
