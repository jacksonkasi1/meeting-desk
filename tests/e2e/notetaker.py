"""The Notetaker records a meeting in its own small window.

Usage: python3 tests/e2e/notetaker.py [folder for pictures]

Needs no models. Records a few seconds from the default microphone and deletes
them.
"""

import json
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


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-notetaker-"))
pictures = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None
d = Desk(home / "data")
SMALL = "notetaker"
NOTE = "document.querySelector('[contenteditable=true]')"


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


def press(name):
    find = f"__t.find({json.dumps(name)}, 'button')"
    d.wait(lambda: inside(SMALL, f"!!{find}"), 5, f"no button named {name}")
    inside(SMALL, f"__t.press({find}); 0")
    time.sleep(0.3)


def write(words):
    inside(SMALL, f"{NOTE}.focus(); getSelection().selectAllChildren({NOTE}); getSelection().collapseToEnd(); "
                  f"document.execCommand('insertText', false, {json.dumps(words)}); 0")


def picture(name):
    if not pictures:
        return
    pictures.mkdir(parents=True, exist_ok=True)
    shot = d.drive / "shot.png"
    shot.unlink(missing_ok=True)
    tmp = d.drive / "in.tmp"
    tmp.write_text(f"//window {SMALL}\n//shot")
    tmp.rename(d.drive / "in.js")
    try:
        d.wait(shot.exists, 5, "no picture")
        shutil.copy(shot, pictures / f"{name}.png")
    except Exception as e:
        print(f"     {name}: {e}", flush=True)


words = lambda: inside(SMALL, "document.body.innerText") or ""
status = lambda: call("main", "recording_status")[1]


try:
    d.start()
    d.wait(lambda: d.ready("float"), 15)
    call("float", "float_press", action="notetaker")
    d.wait(lambda: d.ready(SMALL), 15, "the Notetaker did not open")
    d.wait(status, 15, "it did not record")
    d.wait(lambda: inside(SMALL, f"!!{NOTE}"), 10, "there is nowhere to write")
    check("opening it starts a recording", True)
    write("Ask about the retention clause")
    d.wait(lambda: "retention clause" in json.dumps(call(SMALL, "get_notes_document", meetingId=status()["meetingId"])[1]), 10, "the thought was not saved")
    check("thoughts are saved with the meeting", True)
    picture("notetaker")

    meeting = status()["meetingId"]
    call(SMALL, "close_window")
    before = status()["elapsedMs"]
    time.sleep(1.5)
    check("closing the window does not stop the recording", (status() or {}).get("elapsedMs", 0) > before)
    call("float", "float_press", action="notetaker")
    d.wait(lambda: "retention clause" in words(), 10, "the thought was gone")
    check("opening it again shows the same meeting", status()["meetingId"] == meeting)

    press("Stop")
    d.wait(lambda: status() is None, 15, "it did not stop")
    check("Stop ends the recording", True)
    time.sleep(1)
    picture("notetaker-after")
    found = [m["meeting"]["id"] if "meeting" in m else m["id"] for m in call("main", "list_meetings", query={})[1]]
    check("one meeting is in the list", found == [meeting], str(len(found)))
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
