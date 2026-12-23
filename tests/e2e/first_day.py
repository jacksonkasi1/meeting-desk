"""A new user's first minutes: one small speech model and nothing else.

Usage: python3 tests/e2e/first_day.py <installed-models> <meeting.wav>

<installed-models> holds one speech model and the speech detector, and no model
that tells speakers apart. Records a few seconds from the default microphone
and deletes them.
"""

import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

from desk import Desk

models, audio = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-first-"))
data = home / "data"
data.mkdir()
subprocess.run(["cp", "-Rc", models, data / "models"], check=True)
d = Desk(data)


def done(meeting_id):
    def job():
        found = next(j for j in d.call("list_jobs")[1] if j["meetingId"] == meeting_id)
        return found if found["state"] in ("completed", "failed", "cancelled") else None
    return d.wait(job, 120, "the meeting was not processed")


try:
    d.start()
    settings = d.call("get_settings")[1]
    speech = next(m["descriptor"]["id"] for m in d.call("list_models")[1] if m["status"]["kind"] == "installed" and m["descriptor"]["purpose"] == "speech_to_text")
    if settings["speechModel"] != speech:
        ok, answer = d.call("activate_model", id=speech)
        check("the installed model can be used", ok, str(answer))

    began = time.time()
    d.click("Start Recording", "main button")
    d.wait(lambda: d.js("!!document.querySelector('[role=timer]')"), 15, "recording did not start")
    started = time.time() - began
    status = d.call("recording_status")[1]
    live = lambda: d.call("live_transcript", meetingId=status["meetingId"])[1]
    d.wait(lambda: live() and live()["state"] != "starting", 30, "live words did not start")
    ready = time.time() - began
    check("live words are ready within three seconds", live()["state"] == "on" and ready < 3, f"recording after {started:.1f} s, words after {ready:.1f} s")
    time.sleep(max(0, 5 - ready))
    d.click("Stop Recording", "button")
    job = done(status["meetingId"])
    check("a five-second recording is finished without a speaker model", job["state"] == "completed", str(job["error"]))

    ok, m = d.call("import_audio", path=str(audio), language=None, separateChannels=False)
    job = done(m["id"])
    t = d.call("get_transcript", meetingId=m["id"])[1]
    check("a spoken meeting is written down without a speaker model", job["state"] == "completed" and len(t["segments"]) > 3 and not t["speakers"], f"{len(t['segments'])} passages, {job['error']}")

    ok, answer = d.call("remove_model", id=speech)
    gone = next((m for m in d.call("list_models")[1] if m["descriptor"]["id"] == speech), None)
    check("the only model, in use, can be removed", ok and (not gone or gone["status"]["kind"] == "notInstalled") and not (data / "models" / speech).exists(), str(answer))
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
