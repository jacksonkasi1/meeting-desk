"""Drops several audio files on the window, waits for their transcripts,
summaries and titles.

Usage: python3 tests/e2e/summaries.py <installed-models> <summary-model.gguf> <catalogue-id> <folder of audio> [pictures]

<installed-models> holds a speech model, a speaker model and the speech
detector. The summary model is cloned, not changed.
"""

import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

from desk import Desk

models, summary_model = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
summary_id = sys.argv[3]
audio = pathlib.Path(sys.argv[4]).resolve()
pictures = pathlib.Path(sys.argv[5]) if len(sys.argv) > 5 else None
results = []
NOTE = "Bring the umbrella. See https://example.com/plan"


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


def shot(name):
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        d.shot(pictures / f"{name}.png")


def clone(source, target):
    subprocess.run(["cp", "-Rc", source, target], check=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-summaries-"))
(home / "data").mkdir()
clone(models, home / "data/models")
place = home / "data/models" / summary_id
place.mkdir(exist_ok=True)
clone(summary_model, place / summary_model.name)
info = os.stat(place / summary_model.name)
receipt = {"files": {summary_model.name: [info.st_size, info.st_mtime_ns]}, "imported": None}
(place / "installed.json").write_text(json.dumps(receipt))

files = sorted(p for p in audio.iterdir() if p.suffix == ".wav")
d = Desk(home / "data")
meetings = lambda: [m["meeting"] for m in d.call("list_meetings", query={})[1]]
state = lambda id: d.call("get_summary", meetingId=id)[1]
loaded = lambda: {m["descriptor"]["id"] for m in d.call("list_models")[1] if m["loaded"]}
try:
    d.start()
    for model in d.call("list_models")[1]:
        if model["status"]["kind"] == "installed" and model["descriptor"]["purpose"] != "voice_activity":
            d.call("activate_model", id=model["descriptor"]["id"])
    active = {m["descriptor"]["id"] for m in d.call("list_models")[1] if m["active"]}
    check("the summary model is in use", summary_id in active, sorted(active))

    d.drop(audio)
    d.wait(lambda: f"Adding {len(files)} files" in d.text(), 10, "the dropped files do not show")
    shown = d.text()
    check("dropped files start at once, without a dialog", all(f.name in shown for f in files) and not d.js("!!document.querySelector('[role=dialog]')"), len(files))
    shot("dropped")
    d.wait(lambda: len(meetings()) == len(files), 30, "the files were not imported")

    together = False
    began = time.time()

    def summarised():
        global together
        now = loaded()
        together = together or (summary_id in now and len(now) > 1)
        found = [state(m["id"]) for m in meetings()]
        return found if all(s["summary"] or s["state"]["kind"] == "failed" for s in found) else None

    found = d.wait(summarised, 600, "the meetings were not summarised")
    check("every meeting has a summary", all(s["summary"] for s in found), f"{time.time() - began:.0f} s for {len(found)}")
    check("large models were never loaded together", not together)
    titles = [m["title"] for m in meetings()]
    names = {f.stem for f in files}
    check("every meeting has a title of its own", not names & set(titles), titles)

    first = meetings()[0]
    d.click(first["title"], "main button")
    overview = state(first["id"])["summary"]["overview"]
    d.wait(lambda: overview[:40] in d.text(), 10, "the summary is not shown")
    check("a meeting opens on its summary", True)
    shot("summary")

    note = {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": NOTE}]}]}
    noted = lambda: d.call("get_notes_document", meetingId=first["id"])[1]["doc"]
    check("notes are saved", d.call("save_notes_document", meetingId=first["id"], doc=note)[0] and noted() == note)
    found_by_note = [m["meeting"]["id"] for m in d.call("list_meetings", query={"text": "umbrella"})[1]]
    check("search finds words in notes", found_by_note == [first["id"]], found_by_note)
    for bad in ("file:///etc/hosts", "javascript:alert(1)", "https://user:pass@example.com"):
        check(f"{bad.split(':')[0]} link is refused" if "@" not in bad else "a link with a password is refused", not d.call("open_link", url=bad)[0])

    d.call("rename_meeting", id=first["id"], title="My own title")
    segment = d.call("get_transcript", meetingId=first["id"])[1]["segments"][0]["id"]
    d.call("edit_segment", id=segment, text="We agreed to buy a new printer for the office.")
    check("a correction makes the summary outdated", state(first["id"])["summary"]["outdated"])
    d.call("summarize_meeting", meetingId=first["id"])
    d.wait(lambda: (s := state(first["id"]))["state"]["kind"] == "idle" and not s["summary"]["outdated"], 120, "not rewritten")
    kept = next(m for m in meetings() if m["id"] == first["id"])
    check("a title a person typed stays", kept["title"] == "My own title", kept["title"])

    d.click("AI Models")
    time.sleep(0.5)
    shot("models")

    # Work left at quitting continues at the next start.
    d.call("summarize_meeting", meetingId=first["id"])
    d.quit()
    d.start()
    d.wait(lambda: state(first["id"])["state"]["kind"] == "idle", 120, "the summary did not continue")
    check("a summary continues after quitting", bool(state(first["id"])["summary"]))
    check("notes are still there after a restart", noted() == note)
    raw = b"".join(p.read_bytes() for p in (home / "data").rglob("*") if p.is_file() and p.suffix in (".db", ".sqlite", ".db-wal") or "wal" in p.name)
    check("notes are not readable on disk", raw and b"umbrella" not in raw, f"{len(raw)} bytes searched")
    log = pathlib.Path(home / "data.log").read_text(errors="replace")
    check("nothing that was said is in the log", overview[:30] not in log and "printer" not in log and "umbrella" not in log)
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
