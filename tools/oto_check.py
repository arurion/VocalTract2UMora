#!/usr/bin/env python3
"""Check the oto.ini inside one or two voicebank ZIPs (build_bank output or a browser download).

  tools/oto_check.py A.zip [B.zip]

For every ZIP: the number of entries, how many break tsuru's NO_STRETCH_RANGE rule
(offset + consonant must be before the right-blank position) or point beyond the WAV, how many right
blanks reach into the *next* entry's own sound, and the stretch range (blank position minus
offset + consonant). With two ZIPs it also prints the first entries of the third WAV of each, side by side.

Right blank: blank >= 0 -> wav_length - blank; blank < 0 -> offset + |blank|  (UTAU rule; tsuru
src/utils/voiceBankDiagnostics.ts). oto.ini is Shift_JIS. Needs numpy-free Python only.
"""
import collections
import io
import sys
import wave
import zipfile


def entries(path):
    z = zipfile.ZipFile(path)
    lens = {}
    for n in z.namelist():
        if n.lower().endswith(".wav"):
            w = wave.open(io.BytesIO(z.read(n)))
            lens[n] = w.getnframes() / w.getframerate() * 1000
    out = collections.defaultdict(list)
    for ln in z.read("oto.ini").decode("shift_jis", errors="replace").splitlines():
        if "=" not in ln:
            continue
        wav, rest = ln.split("=", 1)
        f = rest.split(",")
        off, vel, blank, pre, ov = map(float, f[1:6])
        pos = lens[wav] - blank if blank >= 0 else off + abs(blank)
        out[wav].append(dict(alias=f[0], off=off, vel=vel, blank=blank, pre=pre, pos=pos, wl=lens[wav]))
    return out


def report(path):
    e = entries(path)
    total = bad = spill = 0
    stretch = []
    for L in e.values():
        L.sort(key=lambda r: r["off"])
        for i, r in enumerate(L):
            total += 1
            if r["off"] + r["vel"] >= r["pos"] or r["pos"] > r["wl"] + 0.5:
                bad += 1
            nxt = [q for q in L[i + 1:] if q["off"] > r["off"] + 1]
            if nxt and r["pos"] > nxt[0]["off"] + nxt[0]["pre"] + 1:
                spill += 1
            stretch.append(r["pos"] - (r["off"] + r["vel"]))
    stretch.sort()
    print(f"{path.split('/')[-1]:24s} entries={total:4d}  rule violations={bad}  blank reaches next sound={spill}  "
          f"stretch ms min/median/max = {stretch[0]:.0f}/{stretch[len(stretch) // 2]:.0f}/{stretch[-1]:.0f}")
    return e


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    es = [report(p) for p in sys.argv[1:3]]
    if len(es) == 2:
        w = sorted(es[0])[min(2, len(es[0]) - 1)]
        print("\nexample file", w)
        for tag, e in zip(("A", "B"), es):
            for q in sorted(e.get(w, []), key=lambda r: r["off"])[:6]:
                print(f"  {tag} {q['alias']:<7s} off {q['off']:7.0f}  cons {q['vel']:5.0f}  blank {q['blank']:7.0f} -> pos {q['pos']:7.0f} / wav {q['wl']:5.0f}")
