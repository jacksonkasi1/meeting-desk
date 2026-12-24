"""Asks the Assistant about meetings and lets it change things, writes rich
notes and drops pictures, files and links on them.

Usage: python3 tests/e2e/assistant.py <installed-models> <summary-model.gguf> <catalogue-id> <folder of audio> [pictures]

<installed-models> holds a speech model, a speaker model and the speech
detector. The summary model is cloned, not changed.
"""

import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

from desk import Desk

models, summary_model = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
summary_id = sys.argv[3]
audio = pathlib.Path(sys.argv[4]).resolve()
pictures = pathlib.Path(sys.argv[5]) if len(sys.argv) > 5 else None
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


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-assistant-"))
(home / "data").mkdir()
clone(models, home / "data/models")
place = home / "data/models" / summary_id
place.mkdir(exist_ok=True)
clone(summary_model, place / summary_model.name)
info = os.stat(place / summary_model.name)
receipt = {"files": {summary_model.name: [info.st_size, info.st_mtime_ns]}, "imported": None}
(place / "installed.json").write_text(json.dumps(receipt))

picture = home / "plan.png"
subprocess.run(["sips", "-s", "format", "png", "-z", "240", "400", "/System/Library/CoreServices/DefaultDesktop.heic", "--out", picture], check=False, capture_output=True)
if not picture.exists():
    import base64
    picture.write_bytes(base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="))
paper = home / "budget.txt"
paper.write_text("The budget for the garden party is 4,200 euros.")
odd = home / "tool.xyz"
odd.write_text("nothing")

files = sorted(p for p in audio.iterdir() if p.suffix == ".wav")
d = Desk(home / "data")
meetings = lambda: [m["meeting"] for m in d.call("list_meetings", query={})[1]]
summary = lambda id: d.call("get_summary", meetingId=id)[1]
doc = lambda id: d.call("get_notes_document", meetingId=id)[1]["doc"]
FIELD = "document.querySelector('textarea[aria-label=\"Ask the Assistant\"]')"
EDITOR = "document.querySelector('.ProseMirror')"


def kinds(node, found=None):
    found = [] if found is None else found
    if node:
        found.append(node["type"])
        for child in node.get("content", []):
            kinds(child, found)
    return found


def latest():
    return d.call("get_conversation", id=d.call("list_conversations")[1][0]["id"])[1]


def ask(text, seconds=180):
    """Types a question, sends it and returns the finished answer."""
    d.wait(lambda: d.js(f"!!{FIELD}"), 10, "no field to ask in")
    before = len(latest()["messages"]) if d.call("list_conversations")[1] else 0
    d.js(f"__t.type({FIELD}, {json.dumps(text)}); 0")
    time.sleep(0.2)
    began = time.time()
    d.click("Send", "button")
    first = None

    def finished():
        nonlocal first
        talk = latest()
        answer = talk["messages"][-1]
        if first is None and answer["role"] == "assistant" and answer["state"]["kind"] == "writing":
            first = time.time() - began
        done = answer["role"] == "assistant" and answer["state"]["kind"] in ("done", "failed", "stopped")
        return answer if done and answer["id"] not in seen else None

    answer = d.wait(finished, seconds, f"no answer to {text!r}")
    seen.add(answer["id"])
    print(f"     {text!r} took {time.time() - began:.1f} s: {answer['state']['kind']}, {[c['what']['kind'] for c in answer['changes']]}, {answer['text'][:160]!r}", flush=True)
    return answer


def new_talk():
    if d.js("!!__t.find('New conversation', 'button')"):
        d.click("New conversation", "button")


def middle(find):
    box = d.js(f"(() => {{ const r = {find}.getBoundingClientRect(); return [r.x + r.width / 2, r.y + 20]; }})()")
    return f"@{box[0]:.0f},{box[1]:.0f}"


seen = set()
try:
    d.start()
    for model in d.call("list_models")[1]:
        if model["status"]["kind"] == "installed" and model["descriptor"]["purpose"] != "voice_activity":
            d.call("activate_model", id=model["descriptor"]["id"])
    d.drop(audio)
    d.wait(lambda: len(meetings()) == len(files) and all(summary(m["id"])["summary"] for m in meetings()), 400, "not summarised")
    check("no Organise button is left", not d.js("!!__t.find('Organise', 'button')"))
    shot("meetings")

    # A question in a meeting, answered beside it.
    first = meetings()[0]
    id = first["id"]
    d.click(first["title"], "main button")
    d.click("Ask the Assistant", "main button")
    answer = ask("What was this meeting about?")
    check("a question about the meeting is answered", answer["state"]["kind"] == "done" and len(answer["text"]) > 20)
    check("its sources belong to the meeting", all(s["meetingId"] == id for s in answer["sources"]), len(answer["sources"]))
    check("the meeting stays in view", d.heading(first["title"]) or first["title"] in d.text())
    shot("answer")
    if answer["sources"]:
        d.press("document.querySelector('button[aria-label^=\"Source 1\"]')", "for the first source")
        check("a source leads to the meeting", first["title"] in d.text())
        shot("source")

    # A change is only a proposal until it is applied, and can be undone.
    old = summary(id)["summary"]
    answer = ask("Translate the summary into Tamil")
    change = next((c for c in answer["changes"] if c["what"]["kind"] == "summary"), None)
    check("a translation is proposed", change is not None)
    check("a proposal alone changes nothing", summary(id)["summary"] == old)
    if change:
        tamil = lambda text: any("\u0b80" <= c <= "\u0bff" for c in text)
        check("it is in Tamil", tamil(change["what"]["after"]["overview"]))
        shot("proposal")
        d.click("Apply", "button")
        d.wait(lambda: tamil(summary(id)["summary"]["overview"]), 10, "not applied")
        check("Apply changes the summary", True)
        shot("applied")
        d.click("Undo", "aside button, section button")
        d.wait(lambda: summary(id)["summary"]["overview"] == old["overview"], 10, "not undone")
        check("Undo brings it back", True)

    # Notes written by a person, and by the Assistant.
    d.click("My notes", "[role=tab]")
    d.wait(lambda: d.js(f"!!{EDITOR}"), 10, "no editor")
    d.js(f"{EDITOR}.focus(); 0")
    for text in ("# ", "Garden plan"):
        d.js(f"document.execCommand('insertText', false, {json.dumps(text)}); 0")
    d.wait(lambda: "heading" in kinds(doc(id)), 10, "Markdown did not become a heading")
    check("Markdown becomes a heading while typing, and is saved", True)
    d.drop(middle(EDITOR), picture)
    d.wait(lambda: "picture" in kinds(doc(id)), 15, "the picture is not in the notes")
    check("a dropped picture goes into the notes", len(meetings()) == len(files))
    d.drop(middle(EDITOR), paper)
    d.wait(lambda: "file" in kinds(doc(id)), 15, "the file is not in the notes")
    check("a dropped document is attached", True)
    d.drop(middle(EDITOR), "https://example.com/plan")
    d.wait(lambda: "example.com/plan" in json.dumps(doc(id)), 15, "the link is not in the notes")
    check("a dropped link goes into the notes", '"link"' in json.dumps(doc(id)))
    d.drop(middle(EDITOR), odd)
    d.wait(lambda: "tool.xyz" in d.text() or "can't" in d.text(), 10, "nothing is said about the file")
    check("an unknown file is explained", "tool.xyz" in d.text())
    shot("notes")
    d.drop(middle(EDITOR), files[0])
    d.wait(lambda: len(meetings()) == len(files) + 1, 30, "sound dropped on notes was not imported")
    check("sound dropped on the notes is imported", True)
    d.wait(lambda: all(summary(m["id"])["summary"] for m in meetings()), 200, "the new one was not summarised")
    new_talk()
    answer = ask("How much is the budget for the garden party?")
    check("an attached file is read", "4,200" in answer["text"] or "4200" in answer["text"])
    before = doc(id)
    answer = ask("Add a note at the end: call the caterer on Monday")
    change = next((c for c in answer["changes"] if c["what"]["kind"] == "notes"), None)
    check("a note is proposed", change is not None)
    if change:
        check("the notes are not changed yet", doc(id) == before)
        d.click("Apply", "button")
        d.wait(lambda: "caterer" in json.dumps(doc(id)), 10, "the note was not added")
        d.click("Undo", "aside button, section button")
        d.wait(lambda: "caterer" not in json.dumps(doc(id)), 10, "the note was not taken back")
        check("a note is added and taken back", True)

    # All meetings, in the full window.
    d.click("Ask", "nav button")
    new_talk()
    answer = ask("Make a folder for each project")
    check("folders are proposed for the projects", any(c["what"]["kind"] == "library" for c in answer["changes"]), answer["text"][:80])
    shot("folders")
    if answer["changes"]:
        d.click("Apply", "button")
        d.wait(lambda: d.call("list_folders")[1], 10, "no folders")
        made = [(f["name"], f["meetingCount"]) for f in d.call("list_folders")[1]]
        check("the folders are made", all(count for _, count in made), made)
    answer = ask("Open AI Models")
    check("it can lead somewhere", any(c["what"]["kind"] == "open" for c in answer["changes"]))

    # While recording: questions about what was said, and the slim bar.
    d.click("Meetings", "nav button")
    d.start_recording("Now")
    d.wait(lambda: d.js("!!document.querySelector('[role=tab][aria-selected=true]')?.innerText.includes('Transcript')"), 10, "not on the transcript")
    tabs = d.js("[...document.querySelectorAll('[role=tab]')].map((t) => t.innerText.trim())")
    check("a recording has the same three tabs", tabs == ["Transcript", "My notes", "Summary"], tabs)
    check("Stop is in view", d.js("(() => { const r = __t.find('Stop Recording', 'button').getBoundingClientRect(); return r.bottom <= innerHeight && r.right <= innerWidth; })()"))
    shot("recording")
    if not d.js(f"!!{FIELD}"):
        d.click("Ask the Assistant", "main button")
    answer = ask("What did I miss?")
    check("a question during a recording gets an answer", answer["state"]["kind"] == "done", answer["state"])
    check("the recording goes on meanwhile", d.call("recording_status")[1]["phase"] == "recording")
    shot("recording-answer")
    d.click("Stop Recording", "button")
    d.wait(lambda: d.call("recording_status")[1] is None, 20, "it did not stop")

    # Stopping, deleting and what is left on disk.
    d.js(f"__t.type({FIELD}, 'Write a long report about every meeting'); 0")
    d.click("Send", "button")
    d.click("Stop", "button")
    d.wait(lambda: latest()["messages"][-1]["state"]["kind"] in ("stopped", "done"), 10, "it did not stop")
    check("an answer can be stopped", latest()["messages"][-1]["state"]["kind"] == "stopped")
    talks = len(d.call("list_conversations")[1])
    d.quit()
    d.start()
    check("conversations are kept", len(d.call("list_conversations")[1]) == talks, talks)
    d.call("trash_meeting", id=id)
    d.call("delete_trashed", ids=[id])
    left = json.dumps([d.call("get_conversation", id=c["id"])[1] for c in d.call("list_conversations")[1]])
    check("a deleted meeting is gone from the conversations", id not in left)
    raw = b"".join(p.read_bytes() for p in (home / "data").glob("*") if p.is_file())
    check("nothing is readable on disk", raw and b"Garden plan" not in raw and b"caterer" not in raw and b"4,200 euros" not in raw, len(raw))
    log = pathlib.Path(home / "data.log").read_text(errors="replace")
    check("nothing of it is in the log", not any(w in log for w in ("Garden", "caterer", "euros")))
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
