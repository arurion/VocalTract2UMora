// SPDX-License-Identifier: GPL-3.0-or-later

export type TextFileEncoding = "utf-8" | "utf-8-bom" | "utf-16le" | "utf-16be" | "shift_jis";

export interface DecodedText {
  text: string;
  encoding: TextFileEncoding;
}

function normalizeText(s: string): string {
  return s.replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n");
}

/**
 * Decodes a plain-text recording list from raw file bytes.
 * Handles UTF-8 / UTF-16 BOMs, strict UTF-8, and Shift_JIS (CP932) used by
 * traditional UTAU / OREMO recording lists, and normalises CRLF line endings.
 */
export function decodeTextBytes(bytes: Uint8Array): DecodedText {
  if (bytes.length >= 3 && bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf) {
    return {
      text: normalizeText(new TextDecoder("utf-8").decode(bytes.subarray(3))),
      encoding: "utf-8-bom",
    };
  }
  if (bytes.length >= 2 && bytes[0] === 0xff && bytes[1] === 0xfe) {
    return {
      text: normalizeText(new TextDecoder("utf-16le").decode(bytes.subarray(2))),
      encoding: "utf-16le",
    };
  }
  if (bytes.length >= 2 && bytes[0] === 0xfe && bytes[1] === 0xff) {
    return {
      text: normalizeText(new TextDecoder("utf-16be").decode(bytes.subarray(2))),
      encoding: "utf-16be",
    };
  }
  try {
    return {
      text: normalizeText(new TextDecoder("utf-8", { fatal: true }).decode(bytes)),
      encoding: "utf-8",
    };
  } catch {
    return {
      text: normalizeText(new TextDecoder("shift_jis").decode(bytes)),
      encoding: "shift_jis",
    };
  }
}
