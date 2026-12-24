"""Summarises all meetings that never had a summary, with one button.

Usage: python3 tests/e2e/older_meetings.py <installed-models> <summary-model.gguf> <folder of audio> [pictures]

The summary model must write a usable answer; the smallest in the catalogue does.
The audio is two or more files with speech, and one with only a few words.
"""

import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

from desk import Desk

models, summary_model = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
audio = pathlib.Path(sys.argv[3]).resolve()
pictures = pathlib.Path(sys.argv[4]) if len(sys.argv) > 4 else None
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


def shot(name):
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        d.shot(pictures / f"{name}.png")


def clone(source, target):
    subprocess.run(["cp", "-Rc", source, target], check=True)


def install():
    """Adds the model as one that a person imported."""
    sha = hashlib.sha256(summary_model.read_bytes()).hexdigest()
    place = home / "data/models" / f"imported-{sha[:16]}"
    place.mkdir()
    clone(summary_model, place / "model.gguf")
    info = os.stat(place / "model.gguf")
    descriptor = {
        "id": place.name, "name": "Test writer", "version": "unknown", "purpose": "summary", "runtime": "llama.cpp",
        "languages": ["multilingual"], "platforms": ["macos-aarch64"], "memoryBytes": info.st_size * 2, "gpu": True,
        "wordTimestamps": False, "license": "unknown", "files": [{"name": "model.gguf", "url": "", "sha256": sha, "bytes": info.st_size}],
    }
    receipt = {"files": {"model.gguf": [info.st_size, info.st_mtime_ns]}, "imported": descriptor}
    (place / "installed.json").write_text(json.dumps(receipt))


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-older-"))
(home / "data").mkdir()
clone(models, home / "data/models")

files = sorted(p for p in audio.iterdir() if p.suffix == ".wav")
d = Desk(home / "data")
meetings = lambda: [m["meeting"] for m in d.call("list_meetings", query={})[1]]
state = lambda id: d.call("get_summary", meetingId=id)[1]
backlog = lambda: (lambda b: (b["missing"], b["waiting"]))(d.call("summary_backlog")[1])


def use_installed():
    for model in d.call("list_models")[1]:
        if model["status"]["kind"] == "installed" and model["descriptor"]["purpose"] != "voice_activity" and not model["active"]:
            d.call("activate_model", id=model["descriptor"]["id"])


try:
    d.start()
    use_installed()
    d.drop(audio)
    done = ("ready", "needs_review", "completed")
    d.wait(lambda: len(meetings()) == len(files) and all(m["status"] in done for m in meetings()), 300, "not transcribed")
    letters = lambda id: sum(c.isalnum() for s in d.call("get_transcript", meetingId=id)[1]["segments"] for c in s["text"])
    enough = {m["id"] for m in meetings() if letters(m["id"]) >= 100}
    many = len(enough)
    offer = f"{many} meetings have no summary yet"
    check("one meeting has too few words to be offered", 2 <= many == len(files) - 1, many)
    d.wait(lambda: offer in d.text(), 10, "the button is not offered")
    check("older meetings are offered without a summary model", backlog() == (many, 0), backlog())
    ok, error = d.call("summarize_all")
    check("without a model nothing is queued, and the reason is given", not ok and error["code"] == "model_missing" and backlog() == (many, 0), error)
    d.click("Open AI Models", "main button")
    d.wait(lambda: d.heading("AI Models"), 5, "AI Models did not open")
    check("the button leads to the summary models", True)

    d.quit()
    install()
    d.start()
    settings = d.call("get_settings")[1]
    d.call("update_settings", settings={**settings, "autoSummary": False})
    use_installed()
    d.wait(lambda: offer in d.text(), 10, "the button is not offered")
    shot("offered")
    renamed = next(m["id"] for m in meetings() if m["id"] in enough)
    d.call("rename_meeting", id=renamed, title="My own title")

    # A recording has the Mac to itself, so that the batch has to wait.
    d.start_recording("Now")
    d.click("Meetings")
    d.click("Summarise all", "main button")
    d.wait(lambda: f"{many} summaries to write after the recording" in d.text(), 5, "the batch is not shown")
    check("the batch waits during a recording", backlog() == (0, many), backlog())
    shot("waiting")
    d.click("Stop summarising", "main button")
    d.wait(lambda: offer in d.text(), 5, "Stop did not end the batch")
    check("Stop gives all of them up", backlog() == (many, 0), backlog())
    check("Stop did not end the recording", d.call("recording_status")[1] is not None)
    d.click("Summarise all", "main button")
    d.wait(lambda: backlog() == (0, many), 5, "not queued again")
    d.call("stop_recording")
    d.quit()

    d.start()
    settled = lambda: backlog()[1] == 0
    d.wait(settled, 300, "the batch did not continue after a restart")
    old = [m for m in meetings() if m["id"] in enough]
    found = [state(m["id"]) for m in old]
    check("the batch continues after a restart and writes all", all(s["summary"] for s in found), [s["state"] for s in found if not s["summary"]])
    check("a title a person typed stays", any(m["id"] == renamed and m["title"] == "My own title" for m in old))
    d.wait(lambda: "no summary yet" not in d.text() and "Summarising your" not in d.text(), 10, "the row stays")
    check("the row goes when nothing is left", True)
    shot("done")
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
