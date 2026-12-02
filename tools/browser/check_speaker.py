#!/usr/bin/env python3
"""Custom speaker file: load a .speaker in the skeleton editor, then use the consonant editor and
the scrub preview with it (the consonant model is re-created by the store; the view must follow).
Screenshot: /tmp/speaker.png. Usage: check_speaker.py [path/to/file.speaker]"""
import os
import sys
import time

from selenium.webdriver.common.by import By

from common import make_driver, open_view, text, wait_until

HERE = os.path.dirname(os.path.abspath(__file__))
SPEAKER = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else os.path.join(HERE, "..", "..", "resources", "JD3.speaker")
d = make_driver(height=1500)
buttons = lambda css, label: [b for b in d.find_elements(By.CSS_SELECTOR, css) if b.text.startswith(label)][0]
slider = lambda j: d.find_elements(By.CSS_SELECTOR, "#c-controls input[type=range]")[j]
nudge = lambda j, dv: d.execute_script("arguments[0].value = String(parseFloat(arguments[0].value) + arguments[1]); arguments[0].dispatchEvent(new Event('input'))", slider(j), dv)
ok = True
def check(name, cond):
    global ok
    ok &= bool(cond)
    print(("PASS" if cond else "FAIL"), name)
try:
    open_view(d, "geometry")
    d.find_element(By.ID, "g-speaker-file").send_keys(SPEAKER)
    time.sleep(1.5)
    status = d.find_element(By.CSS_SELECTOR, "#view-geometry .status[role=status]").text
    print("status:", status)
    check("speaker loaded without error", "読み込みました" in status)
    # Switch to the consonant view WITHOUT reloading (a reload would hide a dangling model).
    d.execute_script("location.hash = '#consonant'")
    time.sleep(1.5)
    buttons("#c-controls .seg button", "え").click()
    time.sleep(0.5)
    nudge(9, 0.3)                      # TCY: creates an override for (this consonant, え)
    time.sleep(0.5)
    label = buttons("#c-controls .seg button", "え").text.replace("\n", " ")
    print("え button:", label)
    check("slider edit creates an override on the new model", "上書き" in label)
    check("edit count of the consonant went up", d.find_element(By.CSS_SELECTOR, ".pick[aria-pressed=true] .badge").text.startswith("編集"))
    d.save_screenshot("/tmp/speaker.png")
    # Triangle click: needs the re-read vowel triangle.
    tri = d.find_element(By.ID, "c-tri")
    d.execute_script("arguments[0].dispatchEvent(new MouseEvent('click', {clientX: arguments[0].getBoundingClientRect().left + 20, clientY: arguments[0].getBoundingClientRect().top + 20, bubbles: true}))", tri)
    time.sleep(0.5)
    # Scrub preview with the loaded speaker (the worker re-creates its Engine from the XML).
    d.execute_script("location.hash = '#scrub'")
    time.sleep(1.5)
    d.find_element(By.XPATH, "//button[contains(@class,'chip')][.//span[text()='か']]").click()
    status = lambda: d.find_element(By.CSS_SELECTOR, "#s-controls .status[role=status]").text
    wait_until(lambda: "閉鎖" in status(), 120)
    print("scrub status:", status())
    check("scrub renders /k/ closure with the loaded speaker", "閉鎖" in status())
    # Reload: the speaker must be restored from localStorage.
    d.refresh(); time.sleep(3.5)
    open_view(d, "geometry")
    check("speaker restored after reload", "JD3" in d.find_element(By.CSS_SELECTOR, "#view-geometry").text or "現在:" in d.find_element(By.CSS_SELECTOR, "#view-geometry").text)
finally:
    d.quit()
print("ALL PASS" if ok else "SOME FAILED")
sys.exit(0 if ok else 1)
