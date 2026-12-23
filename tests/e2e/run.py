"""End-to-end test of the real app window with real models.

Usage: python3 tests/e2e/run.py <installed-models> <meeting.wav> <script.ref> [screenshots]

<installed-models> is a copy of an app's models folder, or the word local for
the models Handy and FluidVoice have on this Mac.

Build first: pnpm build:test-app
Records less than a minute from the default microphone and deletes it.
"""

import pathlib
import shutil
import subprocess
import sys
import tempfile
import threading
import time

from desk import Desk

models, audio, script = (pathlib.Path(p).resolve() for p in sys.argv[1:4])
shots = pathlib.Path(sys.argv[4]) if len(sys.argv) > 4 else None
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


def shot(d, name):
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        d.shot(shots / f"{name}.png")


def meeting(d, title):
    _, items = d.call("list_meetings", query={})
    return next((i for i in items if i["meeting"]["title"] == title), None)


def finished(d, title, seconds=240):
    def done():
        m = meeting(d, title)
        state = m and m["job"] and m["job"]["state"]
        return m if state in ("completed", "failed", "cancelled") else None
    return d.wait(done, seconds, f"{title} was not processed")


def transcript(d, title):
    return d.call("get_transcript", meetingId=meeting(d, title)["meeting"]["id"])[1]


class Connections(threading.Thread):
    """Watches the app and its workers for any network socket."""

    def __init__(self):
        super().__init__(daemon=True)
        self.seen, self.samples, self.stop = set(), 0, False

    def run(self):
        while not self.stop:
            pids = subprocess.run(["pgrep", "-f", "Meeting Desk.app/Contents/MacOS"], capture_output=True, text=True).stdout.split()
            if pids:
                out = subprocess.run(["lsof", "-nP", "-a", "-i", "-p", ",".join(pids)], capture_output=True, text=True).stdout
                self.seen.update(out.splitlines()[1:])
                self.samples += 1
            time.sleep(0.5)


def plaintext(folder, words):
    """Files holding transcript words or raw audio headers."""
    needles = [w.encode() for w in words] + [w.encode("utf-16-le") for w in words]
    found = []
    for f in folder.rglob("*"):
        if not f.is_file() or "models" in f.relative_to(folder).parts or "drive" in f.relative_to(folder).parts:
            continue
        data = f.read_bytes()
        if data[:4] in (b"RIFF", b"caff", b"fLaC") or data[:15] == b"SQLite format 3" or any(n in data for n in needles):
            found.append(f.name)
    return found


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-e2e-"))
data = home / "data"
data.mkdir()
if sys.argv[1] != "local":
    subprocess.run(["cp", "-Rc", models, data / "models"], check=True)
shutil.copy(audio, home / "Board review.wav")
original = (home / "Board review.wav").read_bytes()
lines = [l.split("\t") for l in script.read_text().splitlines()]
network = Connections()
d = Desk(data)
try:
    d.start()
    network.start()
    if sys.argv[1] == "local":
        others = d.call("local_models")[1]["models"]
        # The last speech model stays in use.
        for name in ("Nemotron 3 Speakers", "Cohere Transcribe 2", "Whisper Large v3"):
            ok, answer = d.call("use_local_model", id=next(m["id"] for m in others if m["name"] == name))
            check(f"{name} can be used", ok, "" if ok else str(answer))
    main_model = next(m["descriptor"]["name"] for m in d.call("list_models")[1] if m["active"] and m["descriptor"]["purpose"] == "speech_to_text")
    check("empty state offers the first recording", "Record your first meeting" in d.text())
    shot(d, "empty")

    ok, m = d.call("import_audio", path=str(home / "Board review.wav"), language=None, separateChannels=False)
    check("import is accepted", ok, "" if ok else str(m))
    d.open_progress()
    d.wait(lambda: "Board review" in d.text(), 5)
    shot(d, "queue")

    # Recording works while another meeting is being processed.
    d.click("Meetings")
    began = time.time()
    status = d.start_recording("Microphone check")
    check("one click starts a recording", d.js("!document.querySelector('[role=dialog]')"), f"{time.time() - began:.1f} s with naming it")
    live = lambda: d.call("live_transcript", meetingId=status["meetingId"])[1]
    d.wait(lambda: live() and live()["state"] != "starting", 90, "live words did not start")
    check("live words start", live()["state"] in ("on", "behind"), str(live()["message"]))
    shot(d, "recording")
    job = meeting(d, "Board review")["job"]["state"]
    check("processing makes room for live words", job == "queued", job)
    d.open_setup()
    shot(d, "recording-setup")
    d.key("Escape")
    ok, now = d.call("set_recording_language", language="en")
    kept = meeting(d, "Microphone check")["meeting"]["language"]
    check("the language can be changed while recording", ok and now["language"] == kept == "en", str(now))
    d.wait(lambda: live()["state"] == "on", 30, "live words did not come back")
    split = [{**s, "separateChannels": not s["separateChannels"]} for s in now["sources"]]
    ok, now = d.call("set_recording_sources", sources=split)
    check("the microphone can be changed while recording", ok and now["sources"] == split and now["phase"] == "recording", str(now))
    d.call("set_recording_sources", sources=status["sources"])
    ok, _ = d.call("pause_recording")
    a = d.call("recording_status")[1]["elapsedMs"]
    time.sleep(1.5)
    b = d.call("recording_status")[1]["elapsedMs"]
    check("pause stops the clock", ok and abs(b - a) < 200, f"{a} to {b} ms")
    d.call("resume_recording")
    time.sleep(3)
    d.terminate()
    time.sleep(1)
    check("quitting asks first while recording", d.process.poll() is None and d.call("recording_status")[1] is not None)
    d.click("Stop Recording", "button")
    d.wait(lambda: d.call("recording_status")[1] is None, 20)
    rec = meeting(d, "Microphone check")
    check("microphone recording is saved", rec and 5000 < rec["meeting"]["durationMs"] < 100000, str(rec and rec["meeting"]["durationMs"]))

    m = finished(d, "Board review")
    check("real transcription completes", m["job"]["state"] == "completed", f"{m['job']['state']}, {m['job']['elapsedMs']} ms, {m['job']['error']}")
    t = transcript(d, "Board review")
    voices = {l[2] for l in lines}
    check("speaker count", len(t["speakers"]) == len(voices), f"{len(t['speakers'])} of {len(voices)}")
    mapped, right = {}, 0
    for start, end, who, _ in lines:
        mid = (float(start) + float(end)) * 500
        s = next((s for s in t["segments"] if s["startMs"] <= mid <= s["endMs"]), None)
        if s and mapped.setdefault(who, s["speakerId"]) == s["speakerId"]:
            right += 1
    check("speaker attribution", right == len(lines), f"{right} of {len(lines)} lines")
    for start, end, _, text in lines:
        if any(ord(c) > 0x900 for c in text):
            mid = (float(start) + float(end)) * 500
            s = next((s for s in t["segments"] if s["startMs"] <= mid <= s["endMs"]), None)
            check("speech stays in its own language", s and any(ord(c) > 0x900 for c in s["text"]), s["text"] if s else "missing")

    d.click("Meetings")
    d.click("Board review")
    d.wait(lambda: "Speaker 1" in d.text(), 5)
    shot(d, "transcript")
    d.click("Edit Speakers")
    d.type("Name of Speaker 1", "Asha Rao")
    d.key("Enter")
    d.wait(lambda: any(s["name"] == "Asha Rao" for s in transcript(d, "Board review")["speakers"]), 5, "rename was not saved")
    shot(d, "edit-speakers")
    d.click("Close")
    d.wait(lambda: d.text().count("Asha Rao") >= 3, 5)
    check("renaming updates every passage", True)

    first = transcript(d, "Board review")["segments"][0]
    d.click("Edit text")
    d.js("__t.type(document.querySelector('textarea'), 'Corrected by hand.'); 0")
    d.key("Enter")
    d.wait(lambda: transcript(d, "Board review")["segments"][0]["text"] == "Corrected by hand.", 5, "edit was not saved")
    d.click("Undo")
    d.wait(lambda: transcript(d, "Board review")["segments"][0]["text"] == first["text"], 5, "undo did not restore the text")
    check("inline edit and undo", True)

    second = t["segments"][1]
    ok, after = d.call("reassign_segment", id=second["id"], speakerId=t["segments"][0]["speakerId"])
    changed = [i for i, (x, y) in enumerate(zip(t["segments"], after["segments"])) if x["speakerId"] != y["speakerId"]]
    check("correcting one passage leaves the others", ok and changed == [1], str(changed))
    d.call("undo_edit", meetingId=meeting(d, "Board review")["meeting"]["id"])

    d.click("Search", "button")
    d.type("Search transcript", "report")
    d.wait(lambda: "1 of" in d.text(), 5, "no search results")
    shot(d, "search")
    check("transcript search counts matches", True)
    d.key("Escape")

    finished(d, "Microphone check")
    check("no plaintext while audio is kept", not plaintext(data, ["auditors", "Chennai", "Asha Rao"]), str(plaintext(data, ["auditors", "Chennai", "Asha Rao"])))

    # Folders, and what a meeting's details say.
    d.click("Meetings")
    board = meeting(d, "Board review")["meeting"]["id"]
    ok, folder = d.call("create_folder", name="Board")
    d.call("set_meeting_folder", meetingId=board, folderId=folder["id"])
    d.click("Folders", "[role=tab]")
    d.click("Board", "main button")
    d.wait(lambda: "Board review" in d.text(), 5, "the folder is empty")
    check("a folder shows only its meetings", "Microphone check" not in d.js("document.querySelector('main').innerText"))
    shot(d, "folder")
    _, about = d.call("meeting_overview", id=board)
    blocks = pathlib.Path(about["audioPath"])
    check("details show the real words and where the audio is", len(about["opening"]) > 50 and blocks.exists() and data.resolve() in blocks.resolve().parents and about["audioBytes"] > 1_000_000, f"{about['audioBytes']} bytes")
    d.call("delete_folder", id=folder["id"])
    check("deleting a folder keeps its meetings", meeting(d, "Board review")["meeting"]["folderId"] is None)
    d.click("All meetings", "[role=tab]")
    shot(d, "meetings")

    # Another model: use it, live and for a meeting, then go back and remove it.
    quick = next((m["descriptor"] for m in d.call("list_models")[1] if m["descriptor"]["live"] and not m["active"] and m["status"]["kind"] == "installed"), None)
    if quick:
        d.click("AI Models")
        d.click("Use Model", row=quick["name"])
        d.wait(lambda: "In Use" in d.row_text(quick["name"]), 90, "the model was not activated")
        shot(d, "model-in-use")
        ok, m = d.call("import_audio", path=str(home / "Board review.wav"), language="en", separateChannels=False)
        d.call("rename_meeting", id=m["id"], title="Second model")
        m = finished(d, "Second model")
        words = " ".join(s["text"] for s in transcript(d, "Second model")["segments"])
        check("another speech model transcribes a meeting", m["job"]["state"] == "completed" and "auditors" in words, f"{quick['name']}, {m['job']['elapsedMs']} ms")
        ok, status = d.call("start_recording", title="Quick words", sources=d.call("get_settings")[1]["sources"], language="en")
        begun = time.time()
        live = lambda: d.call("live_transcript", meetingId=status["meetingId"])[1]
        d.wait(lambda: live() and live()["state"] != "starting", 60, "live words did not start")
        check("live words start with another model", live()["state"] == "on", f"{time.time() - begun:.1f} s, {live()['message']}")
        d.call("stop_recording")
        finished(d, "Quick words")
        d.click("AI Models")
        d.click("Use Model", row=main_model)
        d.wait(lambda: "In Use" in d.row_text(main_model), 90, "the first model was not activated again")
        d.click(f"More actions for {quick['name']}")
        d.click("Remove (", "[role=menuitem]")
        d.js("[...document.querySelectorAll('[role=dialog] button,[role=alertdialog] button')].find((b) => b.innerText.trim() === 'Remove').click(); 0")
        d.wait(lambda: not (data / "models" / quick["id"]).exists(), 10, "the model was not removed")
        check("a removed model leaves its transcripts readable", len(transcript(d, "Second model")["segments"]) > 5)

    # Interrupted recording.
    ok, status = d.call("start_recording", title="Interrupted", sources=d.call("get_settings")[1]["sources"], language=None)
    if ok:
        time.sleep(13)
        d.crash()
        check("no plaintext after a crash", not plaintext(data, ["auditors", "Chennai", "Asha Rao"]))
        d.start()
        m = meeting(d, "Interrupted")
        check("a crash keeps the finished part of a recording", m and m["meeting"]["durationMs"] >= 9000, str(m and (m["meeting"]["durationMs"], m["meeting"]["status"])))
        d.wait(lambda: "was interrupted" in d.text(), 5, "the user was not told about the recovery")
        shot(d, "interrupted")
    else:
        check("second recording starts", False, str(status))

    # Review done: audio goes, transcript stays, also after a restart.
    mid = meeting(d, "Board review")["meeting"]["id"]
    seg = transcript(d, "Board review")["segments"][0]["id"]
    ok, m = d.call("finish_review", id=mid)
    check("finishing review removes the audio", ok and m["audioState"] == "disposed", str(m if not ok else m["audioState"]))
    check("removed audio cannot be played", d.call("play_segment", id=seg)[0] is False)
    check("removed audio cannot be transcribed again", d.call("transcribe_again", meetingId=mid)[0] is False)
    check("no audio blocks are left", not list(data.rglob(f"*{mid}*/*")))
    d.quit()
    d.start()
    t = transcript(d, "Board review")
    check("transcript survives restart and audio removal", len(t["segments"]) >= len(lines) - 1 and any(s["name"] == "Asha Rao" for s in t["speakers"]))
    check("imported file is unchanged", (home / "Board review.wav").read_bytes() == original)
    network.stop = True
    check("no network sockets", not network.seen, f"{network.samples} samples {list(network.seen)[:2]}")
    log = (home / "data.log").read_text(errors="replace")
    check("log holds no transcript", not any(w in log for w in ("auditors", "Chennai", "Asha")), f"{len(log)} bytes")
finally:
    network.stop = True
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
