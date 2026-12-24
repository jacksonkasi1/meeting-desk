"""Quick Notes in its own window: writing, saving, dictating and coming back.
Nothing is recorded, and nothing is typed into other apps.

Usage: python3 tests/e2e/small_windows.py [folder for pictures]

Needs no models and no microphone.
"""

import json
import pathlib
import shutil
import sys
import tempfile
import time

from desk import Desk

WORDS = "Bring the signed copy on Monday."
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-small-"))
pictures = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None
d = Desk(home / "data", {"MEETING_DESK_TEST_WORDS": WORDS})
QUICK = "quick-notes"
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
    d.wait(lambda: inside(QUICK, f"!!{find}"), 5, f"no button named {name}")
    inside(QUICK, f"__t.press({find}); 0")
    time.sleep(0.3)


def write(words):
    inside(QUICK, f"{NOTE}.focus(); getSelection().selectAllChildren({NOTE}); getSelection().collapseToEnd(); "
                  f"document.execCommand('insertText', false, {json.dumps(words)}); 0")


def picture(name):
    if not pictures:
        return
    pictures.mkdir(parents=True, exist_ok=True)
    shot = d.drive / "shot.png"
    shot.unlink(missing_ok=True)
    tmp = d.drive / "in.tmp"
    tmp.write_text(f"//window {QUICK}\n//shot")
    tmp.rename(d.drive / "in.js")
    try:
        d.wait(shot.exists, 5, "no picture")
        shutil.copy(shot, pictures / f"{name}.png")
    except Exception as e:
        print(f"     {name}: {e}", flush=True)


note = lambda: inside(QUICK, f"{NOTE}?.innerText") or ""
notes = lambda: json.dumps(call(QUICK, "quick_notes", query=None)[1])


def open_quick():
    call("float", "float_press", action="quick_notes")
    d.wait(lambda: d.ready(QUICK), 15, "Quick Notes did not open")
    d.wait(lambda: inside(QUICK, f"!!{NOTE}"), 10, "Quick Notes has nowhere to write")


try:
    d.start()
    d.wait(lambda: d.ready("float"), 15)
    open_quick()
    check("Quick Notes opens with a note to write", True)
    check("opening it records nothing", call("main", "recording_status")[1] is None)
    write("Call the vendor")
    d.wait(lambda: "Call the vendor" in notes(), 10, "the note was not saved")
    check("what is written is saved by itself", True)
    picture("quick-written")

    press("Dictate into this note")
    d.wait(lambda: WORDS.split()[-1] in (inside(QUICK, "document.body.innerText") or ""), 8, "the words did not appear")
    picture("quick-dictating")
    call(QUICK, "dictate_here")
    d.wait(lambda: WORDS in note(), 8, "the words did not reach the note")
    check("dictated words go into the note", note().count(WORDS) == 1, note()[:80])
    check("and into no other window", WORDS not in d.text())
    d.wait(lambda: WORDS in notes(), 10, "the dictated words were not saved")

    call(QUICK, "close_window")
    time.sleep(0.5)
    open_quick()
    d.wait(lambda: WORDS in note(), 8, "the note was empty when it came back")
    check("closing and opening again brings it back", "Call the vendor" in note())

    d.quit()
    d.start()
    open_quick()
    d.wait(lambda: WORDS in note(), 10, "the note was gone after quitting")
    check("it is still there after quitting the app", True)
    raw = b"".join(p.read_bytes() for p in (home / "data").rglob("*") if p.is_file() and p.parent.name != "drive")
    check("no word of it can be read on the disk", b"Call the vendor" not in raw and WORDS.encode() not in raw)
    ok, _ = call(QUICK, "delete_meeting", id="x")
    check("this window may not delete meetings", not ok)
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
