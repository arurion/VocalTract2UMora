#!/usr/bin/env python3
"""Scrub view: render `_あかあ`, move to the middle of the /k/ closure, print the values and
save a screenshot (/tmp/scrub.png). Expected: closure (area 0), 2 tongue contacts."""
from selenium.webdriver.common.by import By

from common import make_driver, open_view, text, wait_until

d = make_driver(height=1300)
try:
    open_view(d, "scrub")
    d.find_element(By.XPATH, "//button[contains(@class,'chip')][.//span[text()='か']]").click()
    status = lambda: d.find_element(By.CSS_SELECTOR, "#s-controls .status[role=status]").text
    wait_until(lambda: "閉鎖" in status(), 90)
    print("status:", status())
    d.execute_script("const s=document.getElementById('s-slider'); s.value='388'; s.dispatchEvent(new Event('input'))")
    print({k: text(d, "s-v-" + k) for k in ["time", "mora", "area", "glottis", "gap", "contact"]})
    d.save_screenshot("/tmp/scrub.png")
finally:
    d.quit()
