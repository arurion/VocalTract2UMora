#!/usr/bin/env python3
"""Export view. Without arguments: two short lines (and one unreadable line) in the chosen style,
then the ZIP download. `full [single|vcv|cvvc]`: the whole built-in list (145 lines; about 8
minutes with 2 workers in Firefox on a 2-core sandbox) with progress."""
import glob
import os
import sys
import time
import zipfile

from selenium.webdriver.common.by import By

from common import make_driver, open_view, text, wait_until

full = len(sys.argv) > 1 and sys.argv[1] == "full"
style = sys.argv[2] if len(sys.argv) > 2 else "vcv"
labels = {"single": "単独音", "vcv": "連続音", "cvvc": "CVVC"}
DL = "/tmp/dl-export"
os.makedirs(DL, exist_ok=True)
for f in glob.glob(DL + "/*"):
    os.remove(f)
d = make_driver(DL, height=1000)
try:
    open_view(d, "export")
    print("title:", text(d, "title"), "|", text(d, "e-list-info"))
    for b in d.find_elements(By.CSS_SELECTOR, ".seg button"):
        if b.text.startswith(labels[style]):
            b.click()
    if not full:
        d.execute_script("const t=document.getElementById('e-list'); t.value='_あかさんま\\n_いきしんい\\nxyz'; t.dispatchEvent(new Event('input'))")
        time.sleep(0.5)
        print("list:", text(d, "e-list-info"), "|", text(d, "e-issues"))
    else:
        d.execute_script("const r=[...document.querySelectorAll('#view-export input[type=range]')].find(x=>x.max==='2'); if(r){r.value='2'; r.dispatchEvent(new Event('input'))}")
    d.find_element(By.CSS_SELECTOR, ".btn.primary").click()
    last = ""
    def finished():
        global last
        c = text(d, "e-p-count")
        if full and c != last:
            print(c, flush=True); last = c
        return text(d, "e-p-title") in ("完了", "生成できませんでした", "中止しました")
    wait_until(finished, 1500 if full else 120, 2 if full else 0.5)
    print("result:", text(d, "e-p-title"), "|", d.find_element(By.CSS_SELECTOR, "#e-controls .status[role=status]").text)
    [b for b in d.find_elements(By.CSS_SELECTOR, ".btn") if b.text.startswith("ZIP")][0].click()
    time.sleep(3)
    z = glob.glob(DL + "/*.zip")[0]
    zf = zipfile.ZipFile(z)
    oto = zf.read("oto.ini").decode("cp932").splitlines()
    print("zip:", os.path.getsize(z) // 1024, "KB;", sum(n.endswith(".wav") for n in zf.namelist()), "wavs;", len(oto), "oto lines")
    print("first oto lines:", *oto[:3], sep="\n  ")
    d.save_screenshot("/tmp/export.png")
finally:
    d.quit()
