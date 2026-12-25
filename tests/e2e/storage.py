"""Settings, Storage in the real app: what takes space, and cleaning it.

Usage: python3 tests/e2e/storage.py [folder for pictures]

Needs no models. Records two seconds from the microphone, into a temporary folder.
"""

import json
import math
import pathlib
import shutil
import struct
import sys
import tempfile
import time
import wave

from desk import Desk

results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-storage-"))
pictures = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None
d = Desk(home / "data")


def ask(command, **args):
    ok, value = d.call(command, **args)
    if not ok:
        raise SystemExit(f"{command}: {value}")
    return value


def tone(name):
    path = home / f"{name}.wav"
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1), w.setsampwidth(2), w.setframerate(16000)
        w.writeframes(b"".join(struct.pack("<h", int(6000 * math.sin(i / 8))) for i in range(160000)))
    return str(path)


def picture(name):
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        try:
            d.shot(pictures / f"{name}.png")
        except Exception as e:
            print(f"     {name}: {e}", flush=True)


def storage():
    d.click("Settings", "nav button")
    d.click("Storage", "[role=tab]")
    d.wait(lambda: "Used by Meeting Desk" in d.text(), 5, "the page does not open")


def clean(button, confirm):
    d.click(button, "main button")
    d.wait(lambda: d.js("!!document.querySelector('[role=alertdialog],[role=dialog]')"), 5, "nobody is asked")
    d.click(confirm, "[role=alertdialog] button,[role=dialog] button")


try:
    d.start()
    recorded = d.start_recording("Two")["meetingId"]
    time.sleep(2)
    ask("stop_recording")
    # Without a speech model an import ends before any audio is kept.
    kept = [ask("import_audio", path=tone("One"), language=None, separateChannels=False)["id"], recorded]
    settled = lambda: all(j["state"] in ("failed", "cancelled", "interrupted", "completed") for j in ask("list_jobs"))
    d.wait(settled, 30, "the imports did not end")

    report = ask("storage_report")
    check("recordings and free space are measured", report["audio"]["bytes"] > 0 and report["freeBytes"] > 0)
    storage()
    check("the page names each kind", all(n in d.text() for n in ("Recordings", "Meetings and notes", "Search index", "AI models", "Trash")))
    picture("storage")
    cannot = d.js("__t.find('Delete recordings…', 'main button').disabled")
    check("recordings without a transcript cannot be cleaned", cannot and report["audio"]["kept"] == 1, report["audio"])

    clean("Move to Trash: all meetings…", "Move to Trash")
    d.wait(lambda: len(ask("list_trash")) == 2, 10, "they were not moved")
    check("all meetings go to the Trash", not ask("list_meetings", query={}))
    ask("restore_meeting", id=kept[0])
    d.wait(lambda: d.js("!__t.find('Empty Trash…', 'main button').disabled"), 5, "the page does not follow")
    clean("Empty Trash…", "Empty Trash")
    d.wait(lambda: not ask("list_trash"), 10, "the Trash is not empty")
    left = json.dumps(ask("list_meetings", query={}))
    check("emptying it keeps the restored meeting", kept[0] in left and kept[1] not in left)
    after = ask("storage_report")
    check("the space is free again", after["audio"]["bytes"] == 0 and after["trash"]["bytes"] == 0, after["audio"])

    d.quit()
    d.start()
    check("it is the same after a restart", kept[0] in json.dumps(ask("list_meetings", query={})) and not ask("list_trash"))
finally:
    d.quit()
    time.sleep(0.5)
    shutil.rmtree(home, ignore_errors=True)

print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if results and all(results) else 1)
