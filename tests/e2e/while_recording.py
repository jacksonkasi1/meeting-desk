"""A recording starts at once and carries on while the rest of the app is used.

Usage: python3 tests/e2e/while_recording.py

Needs no models. Records a few seconds from the default microphone and deletes
them.
"""

import pathlib
import shutil
import sys
import tempfile
import time

from desk import Desk

results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-while-"))
d = Desk(home / "data")
status = lambda: d.call("recording_status")[1]
dialog = lambda: d.js("!!document.querySelector('[role=dialog],[role=alertdialog]')")

try:
    d.start()
    d.click("Start Recording", "button")
    d.wait(lambda: d.js("!!document.querySelector('[role=timer]')"), 15, "recording did not start")
    check("it records at once, without a window in between", not dialog())
    first = status()

    for place in ("AI Models", "Settings", "Meetings"):
        d.click(place, "nav button")
        before = status()["elapsedMs"]
        time.sleep(1)
        now = status()
        there = d.heading(place) and not d.js("!!document.querySelector('header [aria-current=page]')")
        check(f"{place} opens and the recording carries on", there and now["meetingId"] == first["meetingId"] and now["elapsedMs"] > before, f"{before} to {now['elapsedMs']} ms")

    d.click("Recording: ", "header button")
    d.wait(lambda: d.js("!!document.querySelector('header [aria-current=page]')"), 5, "the recording did not open again")
    check("one click goes back to the recording", status()["meetingId"] == first["meetingId"])
    d.open_setup()
    check("the microphone and language can be changed there", "Language" in d.text())
    d.key("Escape")
    d.click("Stop Recording", "button")
    d.wait(lambda: not status(), 15, "the recording did not stop")
    d.click("Meetings", "nav button")
    d.wait(lambda: d.heading("Meetings"), 5, "the meetings did not open")
    check("the stopped recording is in the list", d.row_text(first["title"]) != "", first["title"])
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
