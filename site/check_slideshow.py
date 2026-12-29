#!/usr/bin/env python3
"""Opens the built home page in Chrome, tries its slideshow the way a visitor would, and saves pictures of it.

    python3 site/build.py && python3 site/check_slideshow.py --out shots

It needs Chrome and chromedriver, which GitHub's runners have (the Website workflow runs it on every pull request and
keeps the pictures as the "slideshow-pictures" artifact). It talks to chromedriver directly, so it needs no packages.
"""

from __future__ import annotations

import argparse
import base64
import functools
import http.server
import json
import os
import subprocess
import threading
import time
import urllib.request
from pathlib import Path

SITE = Path(__file__).resolve().parent
PORT, DRIVER_PORT = 8099, 9599
TURN = 6  # seconds between pictures, as in static/site.js

STATE = """
const box = document.querySelector('.slides'), q = s => box.querySelector(s);
const seen = [...box.querySelectorAll('.shot img')].map((p, i) => p.hidden ? -1 : i).filter(i => i >= 0);
return {
  seen, caption: q('.slides-text .on').textContent, play: q('[data-play]').getAttribute('aria-label'),
  buttons: !q('.slides-btns').hidden, height: Math.round(document.querySelector('.hero').offsetHeight * 10) / 10,
  sideways: document.documentElement.scrollWidth - innerWidth,
  fetched: performance.getEntriesByType('resource').filter(r => r.name.includes('/img/slides/')).length,
};"""

# What a person would look for in the pictures: everything on screen and in its place, and words that can be read.
LOOK = """
const r = s => document.querySelector(s).getBoundingClientRect(), style = s => getComputedStyle(document.querySelector(s));
const light = c => { const [a, b, d] = c.match(/[\\d.]+/g).slice(0, 3).map(v => (v /= 255) <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4);
  return .2126 * a + .7152 * b + .0722 * d; };
const contrast = (a, b) => { const [x, y] = [light(a), light(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
const shot = r('.slides .shot'), text = r('.slides-text'), btns = [...document.querySelectorAll('.slides-btns button')];
const wrong = [];
if (shot.width < Math.min(innerWidth * .4, 600)) wrong.push('the picture is only ' + shot.width + ' wide');
if (Math.abs(shot.width / shot.height - 1360 / 860) > .05) wrong.push('the picture is stretched: ' + shot.width + 'x' + shot.height);
if (text.top < shot.bottom) wrong.push('the caption runs into the picture');
if (text.right > btns[0].getBoundingClientRect().left) wrong.push('the caption runs into the buttons');
for (const b of btns) {
  const box = b.getBoundingClientRect(), icon = b.firstElementChild.getBoundingClientRect();
  if (Math.round(box.width) !== 48 || Math.round(box.height) !== 48) wrong.push('a button is ' + box.width + 'x' + box.height);
  if (box.right > innerWidth) wrong.push('a button is off the screen');
  if (Math.abs(box.x + box.width / 2 - icon.x - icon.width / 2) > 1.5 || Math.abs(box.y + box.height / 2 - icon.y - icon.height / 2) > 1.5) wrong.push('an icon is off centre');
}
const caption = contrast(style('.slides-text').color, style('.hero').backgroundColor);
const button = contrast(style('.slides-btns button').color, style('.slides-btns button').backgroundColor);
if (caption < 4.5) wrong.push('the caption is hard to read: ' + caption.toFixed(1));
if (button < 4.5) wrong.push('the buttons are hard to read: ' + button.toFixed(1));
return wrong;"""


class Browser:
    def __init__(self) -> None:
        self.base = f"http://127.0.0.1:{DRIVER_PORT}"
        options = {"args": ["--headless=new", "--no-sandbox", "--hide-scrollbars", "--window-size=1280,900"]}
        made = self.call("/session", {"capabilities": {"alwaysMatch": {"browserName": "chrome", "goog:chromeOptions": options}}})
        self.base += "/session/" + made["sessionId"]

    def call(self, path: str, body: dict | None = None, method: str = "POST"):
        data = json.dumps(body or {}).encode() if method == "POST" else None
        req = urllib.request.Request(self.base + path, data, {"Content-Type": "application/json"}, method=method)
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.load(r)["value"]

    def cdp(self, cmd: str, **params):
        return self.call("/goog/cdp/execute", {"cmd": cmd, "params": params})

    def js(self, script: str):
        return self.call("/execute/sync", {"script": script, "args": []})

    def open(self, width: int, height: int, theme: str = "light", calm: bool = False, scripts: bool = True) -> None:
        phone = width < 600
        self.cdp("Emulation.setDeviceMetricsOverride", width=width, height=height, deviceScaleFactor=2 if phone else 1, mobile=phone)
        self.cdp("Emulation.setTouchEmulationEnabled", enabled=phone)
        self.cdp("Emulation.setEmulatedMedia", features=[{"name": "prefers-reduced-motion", "value": "reduce" if calm else "no-preference"}])
        self.cdp("Emulation.setScriptExecutionDisabled", value=False)
        self.call("/url", {"url": f"http://127.0.0.1:{PORT}/404.html"})
        self.js(f"localStorage.setItem('comidex-theme', '{theme}')")
        self.cdp("Emulation.setScriptExecutionDisabled", value=not scripts)
        self.call("/url", {"url": f"http://127.0.0.1:{PORT}/"})

    def state(self) -> dict:
        return self.js(STATE)

    def press(self, selector: str) -> None:
        self.js(f"document.querySelector(`.slides {selector}`).click()")
        time.sleep(0.7)  # the change itself takes a third of a second

    def key(self, name: str) -> None:
        self.cdp("Input.dispatchKeyEvent", type="keyDown", key=name, code=name)
        self.cdp("Input.dispatchKeyEvent", type="keyUp", key=name, code=name)
        time.sleep(0.7)

    def swipe(self, dx: int) -> None:
        r = self.js("document.querySelector('.slides .shot').scrollIntoView({block:'center'});"
                    "const r=document.querySelector('.slides .shot').getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]")
        time.sleep(0.3)
        self.cdp("Input.dispatchTouchEvent", type="touchStart", touchPoints=[{"x": r[0] - dx / 2, "y": r[1]}])
        for step in range(1, 6):
            self.cdp("Input.dispatchTouchEvent", type="touchMove", touchPoints=[{"x": r[0] - dx / 2 + dx * step / 5, "y": r[1]}])
        self.cdp("Input.dispatchTouchEvent", type="touchEnd", touchPoints=[])
        time.sleep(0.7)

    def picture(self, path: Path) -> None:
        path.write_bytes(base64.b64decode(self.cdp("Page.captureScreenshot", format="png")["data"]))


def check(what: str, got, want) -> None:
    print(("ok    " if got == want else "WRONG ") + what + ("" if got == want else f": got {got!r}, wanted {want!r}"))
    if got != want:
        check.failed = True


check.failed = False


def run(b: Browser, out: Path) -> None:
    count = 6
    b.open(1280, 900)
    first = b.state()
    check("it starts on the first picture", first["seen"], [0])
    check("only the first picture was fetched", first["fetched"], 1)
    check("the buttons show", first["buttons"], True)
    b.picture(out / "desktop-light-1.png")
    time.sleep(TURN + 1)
    check("it moves by itself", b.state()["seen"], [1])

    b.press("[data-play]")
    check("pause says it can play again", b.state()["play"], "Play the slideshow")
    time.sleep(TURN + 1)
    check("it stays still when paused", b.state()["seen"], [1])
    b.press("[data-play]")
    time.sleep(TURN + 1)
    check("play carries on", b.state()["seen"], [2])

    b.press("[data-go='-1']")
    b.press("[data-go='-1']")
    check("the back button goes back", b.state()["seen"], [0])
    heights = {first["height"]}
    captions = {first["caption"]}
    for i in range(1, count):
        b.press("[data-go='1']")
        s = b.state()
        check(f"the next button shows picture {i + 1}", s["seen"], [i])
        heights.add(s["height"])
        captions.add(s["caption"])
        b.picture(out / f"desktop-light-{i + 1}.png")
    check("nothing on the page moved", len(heights), 1)
    check("every picture has its own caption", len(captions), count)
    b.press("[data-go='1']")
    check("the last picture leads to the first", b.state()["seen"], [0])

    b.js("document.querySelector('.slides [data-go=\"1\"]').focus()")
    b.key("ArrowLeft")
    check("the left arrow key goes back", b.state()["seen"], [count - 1])
    b.key("ArrowRight")
    check("the right arrow key goes on", b.state()["seen"], [0])

    b.open(1280, 900, calm=True)
    time.sleep(TURN + 1)
    s = b.state()
    check("it doesn't move for people who ask for less motion", (s["seen"], s["play"]), ([0], "Play the slideshow"))
    b.press("[data-go='1']")
    check("they can still move it by hand", b.state()["seen"], [1])

    b.open(1280, 900, scripts=False)
    b.picture(out / "desktop-no-javascript.png")
    b.cdp("Emulation.setScriptExecutionDisabled", value=False)

    heights = set()
    b.open(390, 844)
    for i in range(count):
        s = b.state()
        check(f"phone: picture {i + 1}", (s["seen"], s["sideways"]), ([i], 0))
        heights.add(s["height"])
        b.js("document.querySelector('.slides').scrollIntoView({block:'center'})")
        time.sleep(0.2)
        b.picture(out / f"phone-light-{i + 1}.png")
        b.press("[data-go='1']")
    check("phone: nothing on the page moved", len(heights), 1)
    b.swipe(-200)
    check("phone: a swipe left goes on", b.state()["seen"], [1])
    b.swipe(200)
    check("phone: a swipe right goes back", b.state()["seen"], [0])

    themes = b.js("return [...document.querySelectorAll('#theme option')].map(o => o.value)")
    for theme in themes:
        b.open(1280, 900, theme)
        check(f"{theme}: it looks right", b.js(LOOK), [])
        b.picture(out / f"theme-{theme}.png")
    for width in (320, 390, 768, 1024, 1920):
        b.open(width, 900)
        check(f"{width} wide: it looks right", b.js(LOOK), [])
    b.open(390, 844, "dark")
    b.js("document.querySelector('.slides').scrollIntoView({block:'center'})")
    time.sleep(0.2)
    b.picture(out / "phone-noir.png")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--site", type=Path, default=SITE / "public", help="the built site (default: site/public)")
    ap.add_argument("--out", type=Path, required=True, help="where to save the pictures")
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)

    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *args) -> None:
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), functools.partial(Quiet, directory=str(a.site)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    folder = os.environ.get("CHROMEWEBDRIVER")
    driver = subprocess.Popen([f"{folder}/chromedriver" if folder else "chromedriver", f"--port={DRIVER_PORT}"], stdout=subprocess.DEVNULL)
    try:
        for _ in range(50):
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{DRIVER_PORT}/status", timeout=1)
                break
            except OSError:
                time.sleep(0.2)
        b = Browser()
        try:
            run(b, a.out)
        finally:
            b.call("", method="DELETE")
    finally:
        driver.terminate()
        server.shutdown()
    return 1 if check.failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
