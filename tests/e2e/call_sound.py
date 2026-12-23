"""The other person on a call is recorded, although no microphone hears them well.

Usage: python3 tests/e2e/call_sound.py <installed-models> [pictures]

<installed-models> holds SraVaani 1.5, Speaker separation and the speech
detector. Plays two short sentences quietly through another program, as a call
would, and records them and the default microphone. Everything is deleted.

macOS must allow the terminal to record the sound of this Mac; otherwise the
test says so and stops.
"""

import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import time

from desk import Desk

models = pathlib.Path(sys.argv[1]).resolve()
shots = pathlib.Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-call-"))
shutil.copytree(models, home / "data" / "models")
friend = home / "friend.aiff"
SAID = "Hello, this is your friend on the call. The meeting about the new budget starts tomorrow morning."
subprocess.run(["say", "-v", "Samantha", "-o", friend, SAID], check=True)
d = Desk(home / "data")
status = lambda: d.call("recording_status")[1]
words = lambda text: set(re.findall(r"[a-z]+", text.lower()))
WANTED = {"friend", "meeting", "budget", "tomorrow", "morning"}
try:
    d.start()
    if d.call("computer_sound_permission")[1] != "granted":
        sys.exit("macOS does not allow the sound of this Mac to be recorded from here.")
    d.call("activate_model", id="sravaani-1.5")
    settings = {**d.call("get_settings")[1], "speakerModel": "pyannote-segmentation-3.0-wespeaker", "defaultLanguage": "en"}
    d.call("update_settings", settings=settings)
    d.click("Start Recording", "main button")
    first = d.wait(status, 15, "recording did not start")
    check("a recording includes the sound of the Mac without being told", "computer-sound" in [s["deviceId"] for s in first["sources"]])
    live = lambda: d.call("live_transcript", meetingId=first["meetingId"])[1]
    d.wait(lambda: live() and live()["state"] == "on", 30, "live words did not start")

    level = lambda: next(l for l in status()["levels"] if l["label"] == "Computer sound")
    d.wait(lambda: level()["silent"], 15, "something else is playing on this Mac")
    check("a silent call is no problem", not status()["warnings"], status()["warnings"])
    player = subprocess.Popen(["afplay", "-v", "0.2", friend])
    loudest = -90
    while player.poll() is None:
        loudest = max(loudest, level()["rmsDb"])
    check("the friend is heard", loudest > -50, f"{loudest:.0f} dB")
    time.sleep(2.5)
    said = " ".join(l["text"] for l in live()["lines"])
    check("the friend's words appear live", len(WANTED & words(said)) >= 4, said)
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        d.shot(shots / "call-live.png")

    d.open_setup()
    if shots:
        d.shot(shots / "call-setup.png")
    d.click("Other people on the call", "[role=switch]")
    without = lambda: [s["deviceId"] for s in status()["sources"]]
    d.wait(lambda: "computer-sound" not in without(), 10, "the call was not left out")
    d.click("Other people on the call", "[role=switch]")
    d.wait(lambda: "computer-sound" in without(), 10, "the call was not added again")
    check("the call can be left out and added while recording", len(without()) == 2)
    d.key("Escape")
    d.call("stop_recording")

    def ended():
        job = next((j for j in d.call("list_jobs")[1] if j["meetingId"] == first["meetingId"]), None)
        return job if job and job["state"] in ("completed", "failed", "cancelled") else None

    job = d.wait(ended, 120, "the meeting was not transcribed")
    check("the meeting is transcribed", job["state"] == "completed", job["error"])
    transcript = d.call("get_transcript", meetingId=first["meetingId"])[1]
    lines = [(s["trackIndex"], s["speakerId"], s["text"]) for s in transcript["segments"]]
    text = " ".join(l[2] for l in lines)
    check("the friend is in the transcript", len(WANTED & words(text)) >= 4, text)
    once = [w for w in WANTED if len(re.findall(rf"\b{w}\b", text.lower())) > 1]
    check("nothing is written twice", not once, once)
    who = {l[1] for l in lines if WANTED & words(l[2])}
    check("the friend is one speaker", len(who) == 1 and None not in who, f"{len(who)} labels, {len(transcript['speakers'])} speakers")
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
