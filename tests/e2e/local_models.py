"""Uses the models that other apps have downloaded to this Mac.

Usage: python3 tests/e2e/local_models.py <meeting.wav> [pictures] [app]

Needs models of Handy or FluidVoice, or of the one app named. Reads them, and
checks that they are left as they were.
"""

import pathlib
import shutil
import sys
import tempfile
import time

from desk import Desk

audio = pathlib.Path(sys.argv[1]).resolve()
pictures = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else None
app = sys.argv[3] if len(sys.argv) > 3 else ""
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


def shot(name):
    if pictures:
        d.shot(pictures / f"{name}.png")


def originals():
    home = pathlib.Path.home()
    places = [home / ".cache/huggingface/hub", home / "Library/Caches/WhisperModels", home / "Library/Application Support/com.pais.handy/models", home / "Library/Application Support/FluidAudio/Models", home / "Library/Application Support/FluidVoice/MeetingModels"]
    return {str(f): (f.stat().st_size, f.stat().st_mtime_ns) for p in places for f in p.rglob("*") if f.is_file()}


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-local-"))
d = Desk(home / "data")
before = originals()
try:
    d.start()
    began = time.time()
    ok, found = d.call("local_models")
    check("models of other apps are found", ok and found["models"], f"{[(m['name'], m['app']) for m in found['models']]} in {time.time() - began:.1f} s; own format: {found['unusableFrom']}")
    speakers = [m for m in found["models"] if m["purpose"] == "speaker_diarization" and app in m["app"]]
    speech = [m for m in found["models"] if m["purpose"] == "speech_to_text" and app in m["app"]]
    d.click("AI Models")
    d.wait(lambda: "Already on this Mac" in d.text(), 5, "the found models are not shown")
    check("they are shown without asking", all(m["name"] in d.text() for m in found["models"] if m["purpose"] == "speech_to_text"))
    shot("found")

    def installed(name):
        return next((m for m in d.call("list_models")[1] if m["active"] and m["status"]["kind"] == "installed" and m["descriptor"]["name"].startswith(f"{name} (from")), None)

    def meeting():
        ok, m = d.call("import_audio", path=str(audio), language=None, separateChannels=False)
        ended = lambda: next((j for j in d.call("list_jobs")[1] if j["meetingId"] == m["id"] and j["state"] in ("completed", "failed", "cancelled")), None)
        job = d.wait(ended, 180, "the meeting was not processed")
        return job, d.call("get_transcript", meetingId=m["id"])[1]

    free = shutil.disk_usage(home).free
    began = time.time()
    first = next(m for m in found["models"] if m["purpose"] == "speech_to_text")
    d.click("Use Model", "main button")
    chosen = d.wait(lambda: installed(first["name"]), 90, "the model was not used")
    check("one click uses it", chosen, f"{chosen['descriptor']['name']}, {time.time() - began:.1f} s")
    used = free - shutil.disk_usage(home).free
    check("it takes no second copy of the space", used < first["bytes"] / 4, f"{used / 1e6:.0f} of {first['bytes'] / 1e6:.0f} MB")

    for model in speakers + speech:
        if not installed(model["name"]):
            began = time.time()
            ok, answer = d.call("use_local_model", id=model["id"])
            check(f"{model['name']} can be used", ok and d.wait(lambda: installed(model["name"]), 5), f"{time.time() - began:.1f} s {'' if ok else answer}")
        if model in speakers:
            continue
        job, transcript = meeting()
        words = [s["text"] for s in transcript["segments"]]
        check(f"{model['name']} writes a meeting down", job["state"] == "completed" and len(words) > 3, f"{len(words)} passages, {job['elapsedMs']} ms, {job['error']}")
        if speakers:
            said = [s["speakerId"] for s in transcript["segments"]]
            people = list(dict.fromkeys(said))
            truth = {line.split("\t")[2] for line in audio.with_suffix(".ref").read_text().splitlines()}
            check("the speakers are told apart", len(people) == len(truth), f"{len(people)} of {len(truth)}")
        print("\n".join("     " + w for w in words))
    d.click("AI Models")
    shot("in-use")

    mine = [m["descriptor"]["id"] for m in d.call("list_models")[1] if "(from " in m["descriptor"]["name"]]
    gone = [d.call("remove_model", id=i) for i in mine]
    check("removing them here leaves the other apps' files alone", all(ok for ok, _ in gone) and originals() == before, str(gone))
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
