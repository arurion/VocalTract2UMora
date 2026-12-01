"""Shared helpers of the browser checks (Selenium + Firefox).

Environment variables (defaults are those of docs/DEV_ENVIRONMENT.md):
  FIREFOX      /opt/ff/bin/firefox
  GECKODRIVER  /opt/ff/bin/geckodriver
  BASE         http://localhost:8766
"""
import os
import time

from selenium import webdriver
from selenium.webdriver.common.by import By
from selenium.webdriver.firefox.options import Options
from selenium.webdriver.firefox.service import Service

BASE = os.environ.get("BASE", "http://localhost:8766")


def make_driver(download_dir=None, width=1250, height=1000):
    o = Options()
    o.binary_location = os.environ.get("FIREFOX", "/opt/ff/bin/firefox")
    o.add_argument("-headless")
    if download_dir:
        os.makedirs(download_dir, exist_ok=True)
        o.set_preference("browser.download.folderList", 2)
        o.set_preference("browser.download.dir", download_dir)
        o.set_preference("browser.helperApps.neverAsk.saveToDisk", "application/zip,application/json,application/octet-stream")
    d = webdriver.Firefox(options=o, service=Service(os.environ.get("GECKODRIVER", "/opt/ff/bin/geckodriver")))
    d.set_window_size(width, height)
    return d


def open_view(d, view, wait=3.0):
    """Opens a view of the app (`voice`, `geometry`, `consonant`, `scrub`, `export`)."""
    d.get(f"{BASE}/#{view}")
    time.sleep(wait)


def text(d, element_id):
    return d.find_element(By.ID, element_id).text


def wait_until(predicate, timeout, interval=0.5):
    """Polls until `predicate()` is truthy; returns its value or None on timeout."""
    t0 = time.time()
    while time.time() - t0 < timeout:
        v = predicate()
        if v:
            return v
        time.sleep(interval)
    return None
