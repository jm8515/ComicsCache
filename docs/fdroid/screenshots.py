#!/usr/bin/env python3
"""Takes the store screenshots of the Android app in a running emulator.

Run by the **Store screenshots** workflow (.github/workflows/screenshots.yml). It expects:

- one emulator (or device) on adb, with the ComicsCache debug APK installed;
- a ComicsCache server on the computer running the emulator, port 8585, with the generated sample
  library (all of its pictures are drawn in code, so no one's artwork ends up in the store) and the
  admin password given as --password.

It signs in, then saves four pictures to --out: 1.png home, 2.png a series, 3.png a comic in the reader
(sideways with two pages on tablets), 4.png a book in the text reader. The app is driven with adb and
uiautomator, so the app itself needs no test code.

    python3 docs/fdroid/screenshots.py --out shots/phoneScreenshots --password screenshots [--tablet]
"""

import argparse
import os
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

PACKAGE = "app.comicscache.android"
SERVER = "10.0.2.2:8585"  # the emulator's name for the computer it runs on


def adb(*args, check=True, capture=True):
    r = subprocess.run(["adb", *args], capture_output=capture, check=False)
    if check and r.returncode != 0:
        raise RuntimeError(f"adb {' '.join(args)} failed: {r.stderr.decode(errors='replace').strip()}")
    return r.stdout


def shell(*args, check=True):
    return adb("shell", *args, check=check).decode(errors="replace")


class Node:
    def __init__(self, el):
        self.text = el.get("text", "")
        self.desc = el.get("content-desc", "")
        self.cls = el.get("class", "")
        nums = [int(n) for n in re.findall(r"-?\d+", el.get("bounds", "[0,0][0,0]"))]
        self.x1, self.y1, self.x2, self.y2 = nums
        self.cx, self.cy = (self.x1 + self.x2) // 2, (self.y1 + self.y2) // 2

    def __repr__(self):
        return f"<{self.cls} text={self.text!r} desc={self.desc!r} at {self.cx},{self.cy}>"


def dump():
    """Every node on screen, or [] if the screen couldn't be read just now."""
    for _ in range(3):
        out = shell("uiautomator", "dump", "/sdcard/ui.xml", check=False)
        if "dumped" in out:
            try:
                root = ET.fromstring(adb("exec-out", "cat", "/sdcard/ui.xml"))
                return [Node(el) for el in root.iter("node")]
            except ET.ParseError:
                pass
        time.sleep(1)
    return []


def find(nodes, label, exact=True):
    for n in nodes:
        for value in (n.text, n.desc):
            if (value == label) if exact else value.startswith(label):
                if n.x2 > n.x1 and n.y2 > n.y1:
                    return n
    return None


def wait_for(label, exact=True, timeout=60):
    end = time.time() + timeout
    while time.time() < end:
        nodes = dump()
        n = find(nodes, label, exact)
        if n:
            return n
        dismiss_system_dialogs(nodes)
        time.sleep(1)
    names = sorted({x.text or x.desc for x in dump() if x.text or x.desc})
    raise RuntimeError(f"{label!r} didn't appear on screen. Showing: {names}")


def dismiss_system_dialogs(nodes):
    """Answer "<app> isn't responding" with Wait and the full-screen hint with Got it."""
    g = find(nodes, "Got it")
    if g and find(nodes, "Viewing full screen"):
        tap(g.cx, g.cy)
        time.sleep(1)
    if any("isn't responding" in (x.text or "") for x in nodes):
        w = find(nodes, "Wait")
        if w:
            tap(w.cx, w.cy)
            time.sleep(1)


def settle():
    """Wait until the emulator has finished booting and the launcher is idle."""
    for _ in range(120):
        if shell("getprop", "sys.boot_completed").strip() == "1":
            break
        time.sleep(1)
    time.sleep(15)
    # Don't let the reader's first full-screen view show Android's "swipe down to exit" hint.
    shell("settings", "put", "secure", "immersive_mode_confirmations", "confirmed")
    # Gesture navigation: tablets then tuck the taskbar (and its app icons) away.
    shell("cmd", "overlay", "enable-exclusive", "--category",
          "com.android.internal.systemui.navbar.gestural", check=False)
    shell("am", "broadcast", "-a", "android.intent.action.CLOSE_SYSTEM_DIALOGS")
    dismiss_system_dialogs(dump())


def back_to(label, tries=5):
    """Press Back until the screen with `label` (e.g. Home's Search icon) shows."""
    for _ in range(tries):
        nodes = dump()
        dismiss_system_dialogs(nodes)
        if find(nodes, label):
            return
        shell("input", "keyevent", "KEYCODE_BACK")
        time.sleep(1.5)
    wait_for(label, timeout=10)


def hide_taskbar():
    """Tablets keep a taskbar of other apps' icons along the bottom. It belongs to the home-screen
    app, so switch that off for the run (the emulator is thrown away afterwards)."""
    out = shell("cmd", "package", "resolve-activity", "--brief", "-a", "android.intent.action.MAIN",
                "-c", "android.intent.category.HOME", check=False)
    for line in out.splitlines():
        line = line.strip()
        package = line.split("/")[0]
        if "/" in line and package not in ("android", "com.android.settings"):
            shell("pm", "disable-user", "--user", "0", package, check=False)
            time.sleep(5)
            break


def tap(x, y):
    shell("input", "tap", str(x), str(y))


def tap_on(label, exact=True, timeout=60):
    n = wait_for(label, exact, timeout)
    tap(n.cx, n.cy)
    return n


def screen_size():
    m = re.search(r"(\d+)x(\d+)", shell("wm", "size").splitlines()[-1])
    return int(m.group(1)), int(m.group(2))


def rotate(landscape):
    """Turns the screen. Some tablets (the Pixel C) are sideways at rotation 0, so go by the size."""
    w, h = screen_size()
    upright = "0" if (w > h) == landscape else "1"
    shell("settings", "put", "system", "accelerometer_rotation", "0")
    shell("settings", "put", "system", "user_rotation", upright)
    time.sleep(3)


def save(out, name, settle=4):
    clean_status_bar()  # again: switching the tablet launcher off restarts the status bar
    time.sleep(settle)  # covers and pages load in after the screen appears
    png = adb("exec-out", "screencap", "-p")
    if not png.startswith(b"\x89PNG"):
        raise RuntimeError("screencap didn't return a PNG")
    path = os.path.join(out, name)
    with open(path, "wb") as f:
        f.write(png)
    print(f"Saved {path} ({len(png)} bytes)")


def clean_status_bar():
    """Android's demo mode: a fixed clock, full battery and no notifications in the status bar."""
    shell("settings", "put", "global", "sysui_demo_allowed", "1")
    demo = ["am", "broadcast", "-a", "com.android.systemui.demo", "-e", "command"]
    shell(*demo, "enter")
    shell(*demo, "clock", "-e", "hhmm", "1200")
    shell(*demo, "battery", "-e", "level", "100", "-e", "plugged", "false")
    shell(*demo, "network", "-e", "wifi", "show", "-e", "level", "4", "-e", "mobile", "hide")
    shell(*demo, "notifications", "-e", "visible", "false")


READER_BAR = re.compile(r"^(Page|Chapter) \d+ of \d+$")


def hide_reader_bars():
    """A tap in the middle third of the page shows or hides the reader's bars; tap until they're gone."""
    for _ in range(4):
        nodes = dump()
        dismiss_system_dialogs(nodes)
        if not any(READER_BAR.match(x.text or "") for x in nodes):
            return
        # Below where a short chapter's NEXT CHAPTER button sits, but above the bottom bar.
        w, h = screen_size_now()
        tap(w // 2, h * 62 // 100)
        time.sleep(2)
    raise RuntimeError("The reader's bars wouldn't hide")


def screen_size_now():
    """The screen's size the way it is turned now, from the edges of what's on it."""
    nodes = dump()
    w = max((n.x2 for n in nodes), default=0)
    h = max((n.y2 for n in nodes), default=0)
    if w and h:
        return w, h
    w, h = screen_size()
    m = re.search(r"(?:SurfaceOrientation|orientation)[:=]\s*(\d)", shell("dumpsys", "input"))
    if m and m.group(1) in ("1", "3"):
        return h, w
    return w, h


def open_book(label):
    """From a page that shows the book, opens it in the reader."""
    tap_on(label, exact=False)
    for i in range(40):
        nodes = dump()
        button = find(nodes, "CONTINUE READING") or find(nodes, "READ")
        if button:
            tap(button.cx, button.cy)
            return
        # A search result or a series page can come before the book's own page: tap the book again.
        again = find(nodes, label, exact=False)
        if again and i % 5 == 4:
            tap(again.cx, again.cy)
        time.sleep(1)
    raise RuntimeError(f"No READ button after opening {label!r}")


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", required=True)
    ap.add_argument("--password", required=True)
    ap.add_argument("--tablet", action="store_true", help="read sideways, two pages at a time")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)

    settle()
    if a.tablet:
        hide_taskbar()
    clean_status_bar()
    rotate(False)
    shell("am", "force-stop", PACKAGE)
    shell("am", "start", "-n", f"{PACKAGE}/.MainActivity")

    # Sign in. The form's three boxes are, in order, server, user name and password.
    wait_for("SIGN IN")
    fields = [n for n in dump() if n.cls == "android.widget.EditText"]
    if len(fields) < 3:
        raise RuntimeError(f"Expected 3 text boxes on the sign-in screen, found {fields}")
    for field, value in zip(fields, [SERVER, "admin", a.password]):
        tap(field.cx, field.cy)
        time.sleep(0.5)
        shell("input", "text", value)
    shell("input", "keyevent", "KEYCODE_BACK")  # closes the keyboard
    tap_on("SIGN IN")

    # 1: Home, with the reading the sample library starts with.
    wait_for("KEEP READING", timeout=90)
    save(a.out, "1.png", settle=6)

    # 2: a series.
    tap_on("Library")
    tap_on("Starlight Rangers", exact=False)
    wait_for("ISSUES")
    save(a.out, "2.png", settle=6)

    # 3: a comic in the reader, carrying on from page 5 of issue 3.
    if a.tablet:
        rotate(True)
    open_book("#3")
    time.sleep(6)
    hide_reader_bars()
    save(a.out, "3.png")
    rotate(False)
    back_to("Search")

    # 4: a book in the text reader.
    tap_on("Search")
    box = None
    for _ in range(30):
        box = next((n for n in dump() if n.cls == "android.widget.EditText"), None)
        if box:
            break
        time.sleep(1)
    if not box:
        raise RuntimeError("No search box")
    tap(box.cx, box.cy)
    time.sleep(0.5)
    shell("input", "text", "Quiet%sOrbit")
    shell("input", "keyevent", "KEYCODE_ENTER")
    if a.tablet:
        rotate(True)
    open_book("The Quiet Orbit")
    time.sleep(6)
    hide_reader_bars()
    save(a.out, "4.png")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as e:  # keep a picture of where it stopped, to see what went wrong
        print(f"Screenshots failed: {e}", file=sys.stderr)
        try:
            out = sys.argv[sys.argv.index("--out") + 1]
            os.makedirs(out, exist_ok=True)
            with open(os.path.join(out, "failed.png"), "wb") as f:
                f.write(adb("exec-out", "screencap", "-p"))
        except Exception:
            pass
        sys.exit(1)
