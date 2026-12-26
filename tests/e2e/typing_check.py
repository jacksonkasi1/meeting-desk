"""Marking mistakes for real, in a window of the test's own: the lines under
two misspelled words, the menu of one, and the word put right in the field.
The window is in front for some seconds and the pointer is moved; nothing is
read or clicked if anything else is in front.

Usage: python3 tests/e2e/typing_check.py

Needs no models and no microphone. The terminal needs macOS's Accessibility
permission. `MEETING_DESK_TEST_APP=<binary>` uses another build of the app.
"""

import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

import desk
from desk import Desk

if os.environ.get("MEETING_DESK_TEST_APP"):
    desk.APP = pathlib.Path(os.environ["MEETING_DESK_TEST_APP"])

results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-check-"))
app = home / "Typing Test.app/Contents"
(app / "MacOS").mkdir(parents=True)
(app / "Info.plist").write_text(
    '<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.meetingdesk.typing-test</string>'
    "<key>CFBundleExecutable</key><string>window</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>"
)
here = pathlib.Path(__file__).parent
subprocess.run(["swiftc", "-O", here / "typing_window.swift", "-o", app / "MacOS/window"], check=True)
probe = home / "probe"
subprocess.run(["swiftc", "-O", here / "screen_probe.swift", "-o", probe], check=True)


def until(condition, seconds):
    end = time.time() + seconds
    while time.time() < end:
        value = condition()
        if value:
            return value
        time.sleep(0.1)
    return condition()


def read():
    file = home / "text"
    return file.read_text() if file.exists() else ""


def windows(pid):
    out = subprocess.run([probe, "windows", str(pid)], capture_output=True, text=True).stdout
    return json.loads(out or "[]")


# Off until a person turns it on.
data = home / "data"
setup = Desk(data).start()
settings = setup.call("get_settings")[1]
check("the check is off at first", settings["typingCheck"]["on"] is False)
setup.call("update_settings", settings={**settings, "typingCheck": {**settings["typingCheck"], "on": True}})
setup.quit()

TEXT = "Plese send the reprot today."
(home / "order").write_text(TEXT)
window = subprocess.Popen([app / "MacOS/window", home])
app_desk = Desk(data, {"MEETING_DESK_TEST_WINDOW": str(window.pid)}).start()
pid = app_desk.process.pid


def front():
    subprocess.run(["osascript", "-l", "JavaScript", "-e", f"ObjC.import('AppKit'); $.NSRunningApplication.runningApplicationWithProcessIdentifier({window.pid}).activateWithOptions(3)"], capture_output=True)
    time.sleep(0.4)


def lines():
    """What takes the click under each mistake: as wide as the word, a few points high."""
    return sorted((w for w in windows(pid) if 3 <= w["h"] <= 6 and w["w"] > 10), key=lambda w: w["x"])


try:
    front()
    field = next((w for w in windows(window.pid) if w["w"] > 300), None)
    check("the window of the test is there", field is not None)
    found = until(lambda: len(lines()) == 2 and lines(), 12)
    check("a line stands under each of the two mistakes", bool(found), str(lines()))
    if found:
        inside = all(field["x"] <= w["x"] and w["x"] + w["w"] <= field["x"] + field["w"] and field["y"] <= w["y"] <= field["y"] + field["h"] for w in found)
        check("the lines are in the text field", inside, f"{found} in {field}")
        check("the first word is to the left of the second", found[0]["x"] + found[0]["w"] < found[1]["x"])
        before = windows(pid)
        first = found[0]
        subprocess.run([probe, "click", str(first["x"] + first["w"] / 2), str(first["y"] + first["h"] / 2), str(window.pid)])
        menu = until(lambda: next((w for w in windows(pid) if w not in before and w["h"] > 40), None), 5)
        check("a click on a line opens its menu", bool(menu), str(menu))
        entries = json.loads(subprocess.run([probe, "menu", str(pid)], capture_output=True, text=True).stdout or "[]") if menu else []
        names = [entry["name"] for entry in entries]
        # The menus of the menu bar are listed too, so only the wanted ones are named.
        wanted = ["Please", "Add to Dictionary", "Dismiss"]
        check("the menu has the suggestion and both choices", set(wanted) <= set(names), str([n for n in names if n in wanted]))
        please = next((entry for entry in entries if entry["name"] == "Please"), None)
        if please:
            subprocess.run([probe, "click", str(please["x"]), str(please["y"]), str(window.pid)])
            fixed = until(lambda: read() == "Please send the reprot today.", 5)
            check("the suggestion replaces the word", fixed, read())
            again = until(lambda: len(lines()) == 1 and lines(), 8)
            check("the other mistake is marked again", bool(again), str(lines()))
    check("the field was not otherwise changed", read().endswith("send the reprot today."), read())
finally:
    app_desk.quit()
    window.kill()

print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
