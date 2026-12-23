"""Transcribes one meeting with two models and looks at the version history.
Also checks that the app explains itself when it cannot open its data.

Usage: python3 tests/e2e/version_history.py <meeting.wav> [pictures]

Needs two speech models and a speaker model of Handy or FluidVoice.
"""

import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

from desk import APP, Desk

audio = pathlib.Path(sys.argv[1]).resolve()
pictures = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else None
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-versions-"))
d = Desk(home / "data")
try:
    d.start()
    found = d.call("local_models")[1]["models"]
    speakers = next(m for m in found if m["purpose"] == "speaker_diarization")
    first, second = sorted((m for m in found if m["purpose"] == "speech_to_text"), key=lambda m: m["bytes"])[-2:]

    def use(model):
        ok, answer = d.call("use_local_model", id=model["id"])
        if not ok:
            raise SystemExit(answer)
        named = lambda: any(m["active"] and m["status"]["kind"] == "installed" and m["descriptor"]["name"].startswith(f"{model['name']} (from") for m in d.call("list_models")[1])
        d.wait(named, 90, "the model was not used")

    def finished(count):
        jobs = [j for j in d.call("list_jobs")[1] if j["meetingId"] == meeting["id"]]
        ended = [j for j in jobs if j["state"] in ("completed", "failed", "cancelled")]
        return ended if len(ended) == len(jobs) and jobs and len(versions()) >= count else None

    versions = lambda: d.call("list_transcript_versions", meetingId=meeting["id"])[1]
    use(speakers)
    use(first)
    meeting = d.call("import_audio", path=str(audio), language=None, separateChannels=False)[1]
    d.wait(lambda: finished(1), 180, "the meeting was not processed")
    old = d.call("get_transcript", meetingId=meeting["id"])[1]
    d.call("edit_segment", id=old["segments"][0]["id"], text="Corrected by hand.")

    use(second)
    d.call("transcribe_again", meetingId=meeting["id"])
    d.wait(lambda: finished(3), 180, "the meeting was not processed again")
    saved = versions()
    check("the earlier transcript and the edit are kept", [v["label"] for v in saved] == ["Transcribed again", "Edited text", "Original transcript"], [v["label"] for v in saved])
    names = [v["models"]["speech"]["name"] for v in saved]
    check("every version names its speech model", names[0].startswith(second["name"]) and all(n.startswith(first["name"]) for n in names[1:]), names)
    check("every version names its speaker model", all(v["models"]["speaker"]["name"].startswith(speakers["name"]) for v in saved), saved[0]["models"]["speaker"])

    d.size(1200, 800)
    d.click("Meetings")
    d.click(meeting["title"], "main button")
    d.click("Version history")
    text = d.wait(lambda: (t := d.text()) and "from the version before" in t and t, 10, "the changes are not shown")
    check("the history says what made it and what changed", second["name"] in text and f"before: {first['name']}" in text and "Corrected by hand" in text, next((l for l in text.splitlines() if "from the version before" in l), ""))
    if pictures:
        for theme in ("light", "dark"):
            d.call("update_settings", settings={**d.call("get_settings")[1], "appearance": theme})
            time.sleep(0.8)
            d.shot(pictures / f"history-{theme}.png")

    ok, _ = d.call("restore_transcript_version", meetingId=meeting["id"], versionId=saved[1]["id"])
    now = d.call("get_transcript", meetingId=meeting["id"])[1]
    check("the corrected transcript can be restored", ok and now["segments"][0]["text"] == "Corrected by hand." and now["meeting"]["speechModel"] == saved[1]["models"]["speech"]["id"])
    d.quit()

    # A database that does not open, as when the Keychain refuses its key.
    for secret in (home / "data" / "dev-secrets").iterdir():
        secret.rename(secret.with_suffix(".away"))
    closed = subprocess.Popen([APP], env={**os.environ, "MEETING_DESK_DATA_DIR": str(home / "data")}, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    alert = lambda: subprocess.run(["pgrep", "-P", str(closed.pid), "osascript"], capture_output=True, text=True).stdout.split()
    shown = d.wait(alert, 15, "no message was shown")
    check("the app explains why it cannot open", closed.poll() is None)
    subprocess.run(["kill", *shown])
    check("closing the message ends the app without a crash", closed.wait(10) == 1, closed.returncode)
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
