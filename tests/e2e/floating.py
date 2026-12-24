"""The floating control: its window, its buttons, dragging and what happens to
dictated words. Nothing is typed into other apps, and neither the keys nor the
clipboard of the person at this Mac are used.

Usage: python3 tests/e2e/floating.py [folder for pictures]

Needs no models and no microphone.
"""

import json
import pathlib
import shutil
import sys
import tempfile
import time

from desk import Desk

WORDS = "Let us meet on Thursday at ten."
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-float-"))
pictures = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None
d = Desk(home / "data", {"MEETING_DESK_TEST_WORDS": WORDS})


def inside(window, code):
    return d.js(code, first=f"//window {window}")


def send(line):
    tmp = d.drive / "in.tmp"
    tmp.write_text(line)
    tmp.rename(d.drive / "in.js")
    time.sleep(0.3)


def call(window, command, **args):
    """Runs a command as that window would, and returns (ok, value)."""
    inside(
        window,
        "window.__r = undefined; window.__TAURI_INTERNALS__.invoke("
        f"{json.dumps(command)}, {json.dumps(args)})"
        ".then((v) => { window.__r = [true, v ?? null]; }, (e) => { window.__r = [false, e]; }); 0",
    )
    return d.wait(lambda: inside(window, "window.__r ?? null"), 10)


def picture(window, name):
    if not pictures:
        return
    pictures.mkdir(parents=True, exist_ok=True)
    shot = d.drive / "shot.png"
    shot.unlink(missing_ok=True)
    send(f"//window {window}\n//shot")
    try:
        d.wait(shot.exists, 5, "no picture")
        shutil.copy(shot, pictures / f"{name}.png")
    except Exception as e:
        print(f"     {name}: {e}", flush=True)


size = lambda: inside("float", "[innerWidth, innerHeight]")
status = lambda: call("float", "float_ready")[1]
form = lambda: status()["form"]
text = lambda window: inside(window, "document.body.innerText") or ""

try:
    d.start()
    d.wait(lambda: size() == [56, 20], 10, "the control did not appear at rest")
    check("it rests as a small pill", form() == "rest", f"{size()}")
    picture("float", "rest")

    send("//pointer 28 10")
    d.wait(lambda: form() == "open", 5, "it did not open")
    grown = size()
    names = inside("float", "[...document.querySelectorAll('button')].map((b) => b.getAttribute('aria-label') || b.innerText)")
    check("it opens under the pointer", grown[0] > 100 and len(names) >= 3, f"{grown}, {names}")
    picture("float", "open")
    send("//pointer")
    d.wait(lambda: form() == "rest" and size() == [56, 20], 5, "it did not close")
    check("it closes when the pointer leaves", True)

    send("//pointer 28 10")
    d.wait(lambda: form() == "open", 5, "it did not open again")
    time.sleep(1.5)
    check("it stays open under a pointer that rests", form() == "open")
    send("//pointer lost")
    d.wait(lambda: form() == "rest" and size() == [56, 20], 5, "it stayed open")
    check("it closes even if macOS does not say that the pointer left", True)

    call("float", "float_press", action="dictate")
    d.wait(lambda: status()["dictation"]["phase"] == "listening", 5, "it did not listen")
    d.wait(lambda: WORDS.split()[-1] in text("float"), 5, "the words did not appear")
    check("words appear while a person speaks", True, f"{size()}")
    picture("float", "listening")
    call("float", "float_press", action="dictate")
    d.wait(lambda: status()["dictation"]["phase"] == "card", 5, "there was no card")
    card = status()["dictation"]
    check("without permission the text is copied and shown", card["copied"] and card["text"] == WORDS and card["why"] == "no_permission", card["why"])
    d.wait(lambda: "Cop" in text("float"), 5, "the card is empty")
    check("the card offers its text", WORDS in text("float"), f"{size()}")
    picture("float", "card")
    call("float", "dictation_dismiss")
    d.wait(lambda: size() == [56, 20], 5, "the card did not close")
    check("the card closes", form() == "rest")

    call("float", "float_press", action="dictate")
    call("float", "dictation_cancel")
    time.sleep(0.5)
    check("cancelling leaves nothing", status()["dictation"]["phase"] == "idle")

    before = call("main", "get_settings")[1]["floating"]["place"]
    call("float", "float_drag")
    d.wait(lambda: form() == "rest", 5, "the drag did not end")
    after = call("main", "get_settings")[1]["floating"]["place"]
    check("letting go puts it in a place", after in ("bottom", "left", "right"), f"{before} to {after}")

    ok, value = call("float", "get_settings")
    check("its page may not read the settings", not ok, str(value)[:60])
    ok, value = call("main", "float_height", height=100)
    check("other pages may not operate it", not ok)

    call("float", "float_press", action="quick_notes")
    d.wait(lambda: d.ready("quick-notes"), 15, "Quick Notes did not open")
    time.sleep(1)
    check("Quick Notes opens", len(text("quick-notes")) > 0 or inside("quick-notes", "!!document.querySelector('[contenteditable]')"))
    picture("quick-notes", "quick-notes")
    call("quick-notes", "close_window")
    time.sleep(0.3)
    check("the app goes on when it is closed", d.process.poll() is None and "Settings" in d.text())
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
