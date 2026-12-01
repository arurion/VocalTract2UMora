#!/usr/bin/env python3
"""Consonant editor: select a vowel context, move a number (creates an override), edit a
reference shape, export the JSON, wipe, import it again. Screenshot: /tmp/consonant.png"""
import glob
import json
import os

from selenium.webdriver.common.by import By

from common import make_driver, open_view, text

DL = "/tmp/dl-consonant"
os.makedirs(DL, exist_ok=True)
for f in glob.glob(DL + "/*"):
    os.remove(f)
d = make_driver(DL, height=1500)
note = lambda: d.find_element(By.CSS_SELECTOR, "#c-controls .group:nth-of-type(3) .status").text
buttons = lambda css, label: [b for b in d.find_elements(By.CSS_SELECTOR, css) if b.text.startswith(label)][0]
slider = lambda j: d.find_elements(By.CSS_SELECTOR, "#c-controls input[type=range]")[j]
nudge = lambda j, dv: d.execute_script("arguments[0].value = String(parseFloat(arguments[0].value) + arguments[1]); arguments[0].dispatchEvent(new Event('input'))", slider(j), dv)
try:
    open_view(d, "consonant")
    print(text(d, "title"), "|", text(d, "c-title"), "|", text(d, "c-r-area"), "|", text(d, "c-coords"))
    buttons("#c-controls .seg button", "え").click()
    nudge(9, 0.4)                      # TCY: creates an override for (this consonant, え)
    print("override:", note())
    buttons("#c-controls .seg button", "基準 /iCi/").click()
    nudge(9, -0.2)                     # edits the reference shape /i/
    print("proto:", note())
    d.save_screenshot("/tmp/consonant.png")
    buttons(".btn", "JSON に書き出す").click()
    import time; time.sleep(1.5)
    files = glob.glob(DL + "/*.json")
    j = json.load(open(files[0]))
    print("exported:", {k: list(v) for k, v in j["references"].items()}, [(x["consonant"], x["vowel"]) for x in j["overrides"]])
    buttons(".btn", "すべて初期値").click()
    print("after wipe, badge:", repr(d.find_element(By.CSS_SELECTOR, ".pick[aria-pressed=true] .badge").text))
    # NB: there are several file inputs in the app; take the one of this view
    d.find_element(By.CSS_SELECTOR, "#view-consonant input[type=file]").send_keys(files[0])
    time.sleep(1)
    print("after import, badge:", d.find_element(By.CSS_SELECTOR, ".pick[aria-pressed=true] .badge").text)
finally:
    d.quit()
