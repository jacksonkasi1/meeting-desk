"""Uses a speech model that another app has downloaded to this Mac.

Usage: python3 tests/e2e/local_models.py <meeting.wav> [pictures]

Needs a Whisper or other GGUF model of Handy or FluidVoice. Reads it, and
checks that it is left as it was.
"""

import pathlib
import shutil
import sys
import tempfile
import time

from desk import Desk

audio = pathlib.Path(sys.argv[1]).resolve()
pictures = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else None
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


def shot(name):
    if pictures:
        d.shot(pictures / f"{name}.png")


def originals():
    home = pathlib.Path.home()
    places = [home / ".cache/huggingface/hub", home / "Library/Caches/WhisperModels", home / "Library/Application Support/com.pais.handy/models"]
    return {str(f): (f.stat().st_size, f.stat().st_mtime_ns) for p in places for f in p.rglob("*") if f.is_file()}


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-local-"))
d = Desk(home / "data")
before = originals()
try:
    d.start()
    began = time.time()
    ok, found = d.call("local_models")
    check("models of other apps are found", ok and found["models"], f"{[(m['name'], m['app']) for m in found['models']]} in {time.time() - began:.1f} s; own format: {found['unusableFrom']}")
    model = found["models"][0]
    d.click("AI Models")
    d.wait(lambda: "Already on this Mac" in d.text(), 5, "the found model is not shown")
    check("they are shown without asking", f"Downloaded by {model['app']}" in d.text())
    shot("found")

    free = shutil.disk_usage(home).free
    began = time.time()
    d.click("Use Model", "main button")
    active = lambda: next((m for m in d.call("list_models")[1] if m["active"] and m["status"]["kind"] == "installed" and m["descriptor"]["purpose"] == "speech_to_text"), None)
    chosen = d.wait(active, 90, "the model was not used")
    check("one click uses it", model["name"] in chosen["descriptor"]["name"], f"{chosen['descriptor']['name']}, {time.time() - began:.1f} s")
    used = free - shutil.disk_usage(home).free
    check("it takes no second copy of the space", used < model["bytes"] / 4, f"{used / 1e6:.0f} of {model['bytes'] / 1e6:.0f} MB")
    d.wait(lambda: "Already on this Mac" not in d.text(), 5, "it is still offered")
    shot("in-use")

    ok, m = d.call("import_audio", path=str(audio), language=None, separateChannels=False)
    ended = lambda: next((j for j in d.call("list_jobs")[1] if j["meetingId"] == m["id"] and j["state"] in ("completed", "failed", "cancelled")), None)
    job = d.wait(ended, 180, "the meeting was not processed")
    words = [s["text"] for s in d.call("get_transcript", meetingId=m["id"])[1]["segments"]]
    check("it writes a meeting down", job["state"] == "completed" and len(words) > 3, f"{len(words)} passages, {job['elapsedMs']} ms, {job['error']}")
    print("\n".join("     " + w for w in words))
    if any("\u0900" <= c <= "\u097f" for c in audio.with_suffix(".ref").read_text()):
        check("Hindi stays Hindi", any("\u0900" <= c <= "\u097f" for w in words for c in w))

    ok, answer = d.call("remove_model", id=chosen["descriptor"]["id"])
    check("removing it here leaves the other app's file alone", ok and originals() == before, str(answer))
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
