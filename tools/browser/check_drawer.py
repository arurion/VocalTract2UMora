#!/usr/bin/env python3
"""Mobile drawer: closed drawer is inert/hidden, opening moves focus in, Escape / the close button
/ the scrim close it and return focus to the menu button, desktop width is unaffected.
Screenshots: /tmp/drawer-closed.png /tmp/drawer-open.png"""
import sys
import time

from selenium.webdriver.common.by import By

from common import make_driver

ok = True
def check(name, cond, extra=""):
    global ok
    ok &= bool(cond)
    print(("PASS" if cond else "FAIL"), name, extra)

d = make_driver(width=390, height=800)
try:
    d.get("http://localhost:8766/#geometry"); time.sleep(3.5)
    side = d.find_element(By.ID, "sidebar"); menu = d.find_element(By.ID, "menu")
    isopen = lambda: menu.get_attribute("aria-expanded") == "true"
    inert = lambda: d.execute_script("return document.getElementById('sidebar').inert")
    active = lambda: d.execute_script("const a=document.activeElement; return a ? (a.id || a.tagName + ':' + (a.textContent||'').trim().slice(0,12)) : null")
    d.save_screenshot("/tmp/drawer-closed.png")
    check("closed: sidebar is inert", inert() is True)
    check("closed: sidebar is not visible", not side.is_displayed() or d.execute_script("return getComputedStyle(document.getElementById('sidebar')).visibility") == "hidden")
    # Tab many times: focus must never land in the closed drawer.
    from selenium.webdriver.common.keys import Keys
    seen_in_drawer = False
    for _ in range(12):
        d.switch_to.active_element.send_keys(Keys.TAB)
        if d.execute_script("return document.getElementById('sidebar').contains(document.activeElement)"): seen_in_drawer = True
    check("closed: Tab never enters the drawer", not seen_in_drawer)
    d.execute_script("document.activeElement.blur()")

    menu.click(); time.sleep(0.6)
    d.save_screenshot("/tmp/drawer-open.png")
    check("open: aria-expanded true and not inert", isopen() and inert() is False)
    inside = d.execute_script("return document.getElementById('sidebar').contains(document.activeElement)")
    check("open: focus moved into the drawer", inside, f"(active: {active()})")

    d.switch_to.active_element.send_keys(Keys.ESCAPE); time.sleep(0.6)
    check("Escape closes", not isopen())
    check("Escape returns focus to the menu button", active() == "menu", f"(active: {active()})")

    menu.click(); time.sleep(0.5)
    d.find_element(By.ID, "drawer-close").click(); time.sleep(0.6)
    check("close button closes", not isopen())
    check("close button returns focus to the menu button", active() == "menu", f"(active: {active()})")

    menu.click(); time.sleep(0.5)
    d.execute_script("document.getElementById('scrim').click()"); time.sleep(0.6)
    check("scrim closes", not isopen())

    menu.click(); time.sleep(0.5)
    nav = [b for b in side.find_elements(By.CSS_SELECTOR, "a, button") if b.is_displayed() and b.get_attribute("id") != "drawer-close"]
    nav[-1].click(); time.sleep(1.2)
    check("choosing a view closes the drawer", not isopen(), f"(hash: {d.execute_script('return location.hash')})")
    horiz = d.execute_script("return document.documentElement.scrollWidth - document.documentElement.clientWidth")
    check("no horizontal overflow at 390 px", horiz <= 1, f"(overflow {horiz}px)")

    d.set_window_size(1250, 900); time.sleep(0.8)
    check("desktop: sidebar visible and not inert", side.is_displayed() and inert() is False)
    check("desktop: drawer close button hidden", not d.find_element(By.ID, "drawer-close").is_displayed())
finally:
    d.quit()
print("ALL PASS" if ok else "SOME FAILED")
sys.exit(0 if ok else 1)
