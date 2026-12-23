"""Transcribes a meeting that mixes languages, first without and then with the
languages chosen. Uses a Whisper model of Handy, or the speech model in the
folder MD_MODELS, a copy of an app's models folder.

Usage: python3 tests/e2e/mixed_languages.py <meeting.wav> <language> <language>...

The meeting has a .ref file beside it: start, end, speaker, text.
"""

import os
import pathlib
import shutil
import sys
import tempfile

from desk import Desk

audio = pathlib.Path(sys.argv[1]).resolve()
spoken = sys.argv[2:]
said = [line.split("\t") for line in audio.with_suffix(".ref").read_text().splitlines()]
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-mixed-"))
if os.environ.get("MD_MODELS"):
    shutil.copytree(os.environ["MD_MODELS"], home / "data" / "models")
d = Desk(home / "data")
try:
    d.start()
    if os.environ.get("MD_MODELS"):
        model = next(
            m["descriptor"]
            for m in d.call("list_models")[1]
            if m["status"]["kind"] == "installed" and m["descriptor"]["purpose"] == "speech_to_text"
        )
        ok, answer = d.call("activate_model", id=model["id"])
    else:
        model = next(m for m in d.call("local_models")[1]["models"] if "Whisper" in m["name"])
        ok, answer = d.call("use_local_model", id=model["id"])
    check("the model can be used", ok, answer if not ok else model["name"])
    for candidates in ([], spoken):
        ok, settings = d.call("get_settings")
        ok, answer = d.call("update_settings", settings={**settings, "candidateLanguages": candidates})
        check(f"languages chosen: {candidates or 'none'}", ok, "" if ok else answer)
        ok, meeting = d.call("import_audio", path=str(audio), language=None, separateChannels=False)
        seen = []

        def ended():
            job = next((j for j in d.call("list_jobs")[1] if j["meetingId"] == meeting["id"]), None)
            if job and job["state"] == "transcribing":
                seen.append(job["progress"])
            return job if job and job["state"] in ("completed", "failed", "cancelled") else None

        job = d.wait(ended, 240, "the meeting was not processed")
        check("it is written down", job["state"] == "completed", f"{job['elapsedMs']} ms, {job['error']}")
        check("the progress moves and never goes back", (len(set(seen)) > 3 or job["elapsedMs"] < 10_000) and seen == sorted(seen), f"{len(set(seen))} steps")
        segments = d.call("get_transcript", meetingId=meeting["id"])[1]["segments"]
        strange = [s for s in segments if s["language"] not in spoken]
        if not os.environ.get("MD_MODELS"):
            check("no other language appears", not strange, str(strange))
        elif candidates:
            # Such a model cannot be told which languages to expect.
            check("another language is flagged", all(s["review"] for s in strange), str([s["text"] for s in strange]))
        check("nothing was left out", len(segments) >= len(said) * 0.8, f"{len(segments)} passages for {len(said)} sentences")
        people = {s["speakerId"] for s in segments} - {None}
        print(f"     {len(people)} speakers found, {len({line[2] for line in said})} in the meeting")
        for s in segments:
            print(f"     {s['startMs'] / 1000:6.1f} {s['language']} {s['text']}")
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
