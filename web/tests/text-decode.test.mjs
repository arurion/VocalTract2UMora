// SPDX-License-Identifier: GPL-3.0-or-later
import test from "node:test";
import assert from "node:assert/strict";
import { decodeTextBytes } from "../src/text-decode.ts";

test("decodes Shift_JIS recording list with CRLF", () => {
  // "_あかいかんk\r\n# テスト\r\n" in CP932/Shift_JIS
  const sjis = new Uint8Array([
    0x5f, 0x82, 0xa0, 0x82, 0xa9, 0x82, 0xa2, 0x82, 0xa9, 0x82, 0xf1, 0x6b, 0x0d, 0x0a,
    0x23, 0x20, 0x83, 0x65, 0x83, 0x58, 0x83, 0x67, 0x0d, 0x0a,
  ]);
  const res = decodeTextBytes(sjis);
  assert.equal(res.encoding, "shift_jis");
  assert.equal(res.text, "_あかいかんk\n# テスト\n");
});

test("decodes UTF-8 with BOM and strips leading BOM and CRLF", () => {
  const payload = new TextEncoder().encode("# コメント\r\n_あかさたな\r\n");
  const bom = new Uint8Array(3 + payload.length);
  bom.set([0xef, 0xbb, 0xbf], 0);
  bom.set(payload, 3);
  const res = decodeTextBytes(bom);
  assert.equal(res.encoding, "utf-8-bom");
  assert.equal(res.text, "# コメント\n_あかさたな\n");
});

test("decodes plain UTF-8 without BOM", () => {
  const raw = new TextEncoder().encode("_さしすせそ\n");
  const res = decodeTextBytes(raw);
  assert.equal(res.encoding, "utf-8");
  assert.equal(res.text, "_さしすせそ\n");
});

test("decodes UTF-16LE with BOM", () => {
  // BOM FF FE + "_あ\r\n"
  const utf16le = new Uint8Array([0xff, 0xfe, 0x5f, 0x00, 0x42, 0x30, 0x0d, 0x00, 0x0a, 0x00]);
  const res = decodeTextBytes(utf16le);
  assert.equal(res.encoding, "utf-16le");
  assert.equal(res.text, "_あ\n");
});
