#!/usr/bin/env python3
"""Skeleton editor -> synthesis: the default equals the speaker file's reference (nothing
changes), a new length is stored, shown in the "声への反映" note and sent to the preview worker."""
import time

from selenium.webdriver.common.by import By

from common import make_driver, open_view, wait_until

d = make_driver()
note = lambda: d.find_element(By.CSS_SELECTOR, "#g-controls .group:nth-of-type(4) .status").text
try:
    open_view(d, "geometry")
    print("default:", note())
    d.execute_script("window.__msgs=[]; const p=Worker.prototype.postMessage; Worker.prototype.postMessage=function(m,t){window.__msgs.push(m); return p.call(this,m,t)};")
    s = d.find_elements(By.CSS_SELECTOR, "#g-controls input[type=range]")[0]
    d.execute_script("arguments[0].value='12'; arguments[0].dispatchEvent(new Event('input'))", s)
    print("12 cm:", note())
    d.execute_script("location.hash='#scrub'"); time.sleep(1)
    d.find_element(By.XPATH, "//button[contains(@class,'chip')][.//span[text()='か']]").click()
    wait_until(lambda: "閉鎖" in d.find_element(By.CSS_SELECTOR, "#s-controls .status[role=status]").text, 90)
    print("sent to the worker:", d.execute_script("return (window.__msgs||[]).filter(m => m && m.type==='run').map(m => JSON.stringify(m.speakerGeometry))"))
    d.get(f"{__import__('common').BASE}/#geometry"); time.sleep(3)
    print("after reload:", note())
    d.execute_script("localStorage.removeItem('vt2umora.geometry.v1')")
finally:
    d.quit()
