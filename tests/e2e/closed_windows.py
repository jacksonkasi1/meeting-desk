"""A small window that was closed ends its page after a while, and the app goes
on. Once this ended the whole app, five minutes after closing Quick Notes.

Usage: python3 tests/e2e/closed_windows.py

Needs no models and no microphone. The test app waits four seconds instead of
five minutes.
"""

import json
import pathlib
import shutil
import sys
import tempfile
import time

from desk import Desk

QUICK = "quick-notes"
NOTE = "document.querySelector('[contenteditable=true]')"
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-closed-"))
d = Desk(home / "data")


def inside(window, code):
    return d.js(code, first=f"//window {window}")


def call(window, command, **args):
    inside(
        window,
        "window.__r = undefined; window.__TAURI_INTERNALS__.invoke("
        f"{json.dumps(command)}, {json.dumps(args)})"
        ".then((v) => { window.__r = [true, v ?? null]; }, (e) => { window.__r = [false, e]; }); 0",
    )
    return d.wait(lambda: inside(window, "window.__r ?? null"), 10)


alive = lambda: d.process.poll() is None

try:
    d.start()
    d.wait(lambda: d.ready("float"), 15)
    for round in (1, 2):
        call("float", "float_press", action="quick_notes")
        d.wait(lambda: d.ready(QUICK), 15, "Quick Notes did not open")
        d.wait(lambda: inside(QUICK, f"!!{NOTE}"), 10, "there is nowhere to write")
        if round == 1:
            inside(QUICK, f"{NOTE}.focus(); document.execCommand('insertText', false, 'The blue file'); 0")
            d.wait(lambda: "blue file" in json.dumps(call("main", "quick_notes", query=None)[1]), 10, "not saved")
        else:
            check("it opens again with its note", "blue file" in json.dumps(inside(QUICK, "document.body.innerText")))
        inside(QUICK, "window.__TAURI_INTERNALS__.invoke('close_window'); 0")
        time.sleep(6.5)
        check(f"the app goes on after closing it ({round})", alive() and "Settings" in d.text())
finally:
    if d.process and alive():
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
