// SPDX-License-Identifier: GPL-3.0-or-later
// Browser smoke test of the production build (CI): the app must start (no exception before the
// first view), every view must open, and a two-line voicebank must be generated and downloaded.
//
//   npm run build && npm install --no-save playwright@1.48.0 && npx playwright install chromium
//   node tests/smoke.mjs        (VITE_BASE must be the same as at build time)
import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";
import { chromium } from "playwright";

const base = process.env.VITE_BASE ?? "/";
const port = 4173;
const origin = `http://localhost:${port}`;
const fail = (msg) => { console.error(`SMOKE FAIL: ${msg}`); process.exitCode = 1; };

// Own process group, so that the whole `npx -> vite` tree can be stopped at the end (a leftover
// child would keep the pipe open and the script would never exit).
const server = spawn("npx", ["vite", "preview", "--port", String(port), "--strictPort"], { stdio: ["ignore", "pipe", "inherit"], env: process.env, detached: true });
const stopServer = () => { try { process.kill(-server.pid, "SIGKILL"); } catch { /* already gone */ } };
try {
  await new Promise((resolve, reject) => {
    const t = setTimeout(() => reject(new Error("vite preview did not start")), 30000);
    server.stdout.on("data", (d) => { if (String(d).includes("localhost")) { clearTimeout(t); resolve(); } });
    server.on("exit", (c) => reject(new Error(`vite preview exited (${c})`)));
  });
} catch (e) {
  stopServer();
  console.error(`SMOKE FAIL: ${e}`);
  process.exit(1);
}

const browser = await chromium.launch();
try {
  const page = await browser.newPage({ acceptDownloads: true });
  const errors = [];
  page.on("pageerror", (e) => errors.push(`pageerror: ${e.message}`));
  page.on("console", (m) => { if (m.type() === "error") errors.push(`console: ${m.text()}`); });

  await page.goto(`${origin}${base}#export`);
  // coi-serviceworker may reload the page once; wait for the app itself.
  await page.waitForFunction(() => document.getElementById("title")?.textContent === "音源の書き出し", null, { timeout: 60000 });
  const info = await page.textContent("#e-list-info");
  if (!/145 行/.test(info ?? "")) fail(`built-in list not read: "${info}"`);

  for (const [view, title] of [["voice", "声質エディタ"], ["geometry", "骨格エディタ"], ["consonant", "子音音素エディタ"], ["scrub", "スクラブ・プレビュー"], ["export", "音源の書き出し"]]) {
    await page.click(`.nav-item[data-view="${view}"]`);
    const got = await page.textContent("#title");
    if (got !== title) fail(`view ${view}: title "${got}", expected "${title}"`);
  }

  // Voice editor: a preset must move the designed-voice sliders (and persist for the export).
  await page.click('.nav-item[data-view="voice"]');
  await page.click('#controls .seg button >> text=息の多い声');
  const phonation = await page.evaluate(() => document.querySelectorAll("#controls input[type=range]")[0].value);
  if (phonation !== "0.8") fail(`voice editor: breathy preset left phonation at "${phonation}"`);
  const savedVoice = await page.evaluate(() => localStorage.getItem("vt2umora.voice.v1") ?? "");
  if (!savedVoice.includes('"phonation":0.8')) fail(`voice editor: voice not saved: "${savedVoice}"`);

  // Consonant editor: moving a number must create an override that the status line reports.
  await page.click('.nav-item[data-view="consonant"]');
  if ((await page.locator(".pick").count()) !== 13) fail("consonant editor: expected 13 consonants");
  await page.evaluate(() => {
    const s = document.querySelectorAll("#c-controls input[type=range]")[9];
    s.value = String(Number(s.value) + 0.3);
    s.dispatchEvent(new Event("input"));
  });
  const note = await page.textContent("#c-controls .group:nth-of-type(3) .status");
  if (!/上書き/.test(note ?? "")) fail(`consonant editor: no override reported: "${note}"`);
  await page.evaluate(() => localStorage.removeItem("vt2umora.consonants.v1"));

  // Scrub view: a voiceless plosive must close the tract once and move the tongue.
  await page.click('.nav-item[data-view="scrub"]');
  await page.click(".chip >> text=k 破裂");
  await page.waitForFunction(() => /閉鎖 \d+ 回/.test(document.querySelector("#s-controls .status[role=status]")?.textContent ?? ""), null, { timeout: 120000 });
  const scrubStatus = await page.textContent("#s-controls .status[role=status]");
  if (!/閉鎖 1 回/.test(scrubStatus ?? "")) fail(`scrub: expected one closure, got "${scrubStatus}"`);
  await page.click('.nav-item[data-view="export"]');

  await page.evaluate(() => {
    const ta = document.getElementById("e-list");
    ta.value = "_あか\n_かあ";
    ta.dispatchEvent(new Event("input"));
  });
  await page.click(".btn.primary");
  await page.waitForFunction(() => document.getElementById("e-p-title")?.textContent === "完了", null, { timeout: 180000 });
  const status = await page.textContent("#e-controls .status[role=status]");
  if (!/oto \d+ 件 · WAV 2 本/.test(status ?? "")) fail(`unexpected result: "${status}"`);

  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.click("text=ZIP をダウンロード"),
  ]);
  const bytes = await readFile(await download.path());
  if (bytes.subarray(0, 2).toString() !== "PK" || !bytes.includes(Buffer.from("oto.ini"))) fail("the downloaded file is not a voicebank ZIP");

  if (errors.length) fail(`errors in the page:\n  ${errors.join("\n  ")}`);
  if (!process.exitCode) console.log("smoke test passed:", status);
} catch (e) {
  fail(String(e));
} finally {
  await browser.close();
  stopServer();
}
process.exit(process.exitCode ?? 0);
