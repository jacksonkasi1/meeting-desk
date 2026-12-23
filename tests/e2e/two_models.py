"""Live words come from a quick model while a large one is chosen for the
final transcript.

Usage: python3 tests/e2e/two_models.py <installed-models> <meeting.wav>

<installed-models> holds Whisper Large v3, SraVaani 1.5 and the speech
detector. Records a few seconds from the default microphone and deletes them.
"""

import pathlib
import shutil
import sys
import tempfile
import time

from desk import Desk

models, audio = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-two-"))
shutil.copytree(models, home / "data" / "models")
d = Desk(home / "data")
loaded = lambda: {m["descriptor"]["id"] for m in d.call("list_models")[1] if m["loaded"]}
try:
    d.start()
    ok, answer = d.call("activate_model", id="whisper-large-v3")
    check("the large model is chosen", ok, "" if ok else answer)
    settings = {**d.call("get_settings")[1], "candidateLanguages": ["en", "ta"]}
    d.call("update_settings", settings=settings)

    began = time.time()
    d.click("Start Recording", "main button")
    status = d.wait(lambda: (s := d.call("recording_status")[1]) and s.get("meetingId") and s, 15, "recording did not start")
    live = lambda: d.call("live_transcript", meetingId=status["meetingId"])[1]
    d.wait(lambda: live() and live()["state"] != "starting", 30, "live words did not start")
    check("live words are on", live()["state"] == "on", f"after {time.time() - began:.1f} s, {live().get('message')}")
    check("they come from the quick model", "sravaani-1.5" in loaded() and "whisper-large-v3" not in loaded(), sorted(loaded()))
    time.sleep(2)
    d.call("stop_recording")

    meeting = d.call("import_audio", path=str(audio), language=None, separateChannels=False)[1]
    used = set()

    def ended():
        used.update(loaded())
        job = next((j for j in d.call("list_jobs")[1] if j["meetingId"] == meeting["id"]), None)
        return job if job and job["state"] in ("completed", "failed", "cancelled") else None

    job = d.wait(ended, 240, "the meeting was not processed")
    check("the large model writes the final transcript", job["state"] == "completed" and "whisper-large-v3" in used, f"{job['elapsedMs']} ms, {job['error']}")
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
