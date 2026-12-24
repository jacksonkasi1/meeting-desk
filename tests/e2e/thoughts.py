"""Thoughts written during a recording are kept through its end and a restart.

Usage: python3 tests/e2e/thoughts.py [pictures]

Needs no models. Records a few seconds from the default microphone and deletes
them.
"""

import json
import pathlib
import shutil
import sys
import tempfile

from desk import Desk

pictures = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None
results = []
EDITOR = "document.querySelector('.ProseMirror')"


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


def shot(name):
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        d.shot(pictures / f"{name}.png")


def write(text):
    d.wait(lambda: d.js(f"!!{EDITOR}"), 10, "no editor")
    d.js(f"{EDITOR}.focus(); 0")
    d.js(f"document.execCommand('insertText', false, {json.dumps(text)}); 0")


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-thoughts-"))
d = Desk(home / "data")
status = lambda: d.call("recording_status")[1]
try:
    d.start()
    id = d.start_recording("Garden")["meetingId"]
    saved = lambda: json.dumps(d.call("get_notes_document", meetingId=id)[1]["doc"], ensure_ascii=False)
    shot("recording")
    d.click("My thoughts", "[role=tab]")
    write("# ")
    write("Ask வணக்கம் about tulips")
    d.wait(lambda: "tulips" in saved(), 10, "the thoughts were not saved")
    check("thoughts are saved while recording", '"heading"' in saved() and "வணக்கம்" in saved())
    box = d.js(f"(() => {{ const e = {EDITOR}.getBoundingClientRect(), s = __t.find('Stop Recording', 'button').getBoundingClientRect(); return [s.right <= innerWidth && s.bottom <= innerHeight, e.width > 200]; }})()")
    check("Stop is in view beside them", all(box), box)
    shot("thoughts")
    d.click("Stop Recording", "button")
    d.wait(lambda: not status(), 15, "the recording did not stop")
    d.wait(lambda: "tulips" in d.text(), 10, "the page did not stay with the thoughts")
    check("the finished meeting stays with the thoughts", d.js("document.querySelector('[role=tab][aria-selected=true]').innerText.trim()") == "My thoughts")
    shot("stopped")
    d.quit()
    d.start()
    check("they are there after a restart", "tulips" in saved())
    found = [m["meeting"]["id"] for m in d.call("list_meetings", query={"text": "tulips"})[1]]
    check("search finds them", found == [id], found)
    raw = b"".join(p.read_bytes() for p in (home / "data").glob("*") if p.is_file())
    check("nothing of them is readable on disk", raw and b"tulips" not in raw)
    check("nothing of them is in the log", b"tulips" not in (home / "data.log").read_bytes())
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
