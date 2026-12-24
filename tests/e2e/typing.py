"""Typing for real, into a window of the test's own: the space between two
texts, noticing a corrected name, and Return. The window is in front for some
seconds; nothing is typed if anything else is.

Usage: python3 tests/e2e/typing.py

Needs no models and no microphone. The terminal needs macOS's Accessibility
permission.
"""

import json
import pathlib
import subprocess
import sys
import tempfile
import time

from desk import Desk

results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-typing-"))
app = home / "Typing Test.app/Contents"
(app / "MacOS").mkdir(parents=True)
(app / "Info.plist").write_text(
    '<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.meetingdesk.typing-test</string>'
    "<key>CFBundleExecutable</key><string>window</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>"
)
source = pathlib.Path(__file__).with_name("typing_window.swift")
subprocess.run(["swiftc", "-O", source, "-o", app / "MacOS/window"], check=True)


def read(name):
    file = home / name
    return file.read_text() if file.exists() else ""


def until(condition, seconds):
    end = time.time() + seconds
    while time.time() < end:
        if condition():
            return True
        time.sleep(0.05)
    return False


class Run:
    """The app, which hears `words` in every dictation, and the window."""

    def __init__(self, name, words, **writing):
        self.data = home / name
        for old in ("text", "sent", "order"):
            (home / old).unlink(missing_ok=True)
        setup = Desk(self.data)
        setup.start()
        settings = setup.call("get_settings")[1]
        setup.call("update_settings", settings={**settings, "writing": {**settings["writing"], **writing}})
        setup.quit()
        # The window has to be in front of the app, so its number is known late.
        self.window = subprocess.Popen([app / "MacOS/window", home])
        self.desk = Desk(self.data, {"MEETING_DESK_TEST_WORDS": words, "MEETING_DESK_TEST_WINDOW": str(self.window.pid)})
        self.desk.start()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.desk.quit()
        self.window.kill()

    def front(self):
        subprocess.run(["osascript", "-l", "JavaScript", "-e", f"ObjC.import('AppKit'); $.NSRunningApplication.runningApplicationWithProcessIdentifier({self.window.pid}).activateWithOptions(3)"], capture_output=True)
        time.sleep(0.4)

    def tell(self, command, **args):
        self.desk.js(
            "window.__r = undefined; window.__TAURI_INTERNALS__.invoke("
            f"{json.dumps(command)}, {json.dumps(args)}).then((v) => {{ window.__r = [true, v ?? null]; }}, (e) => {{ window.__r = [false, e]; }}); 0",
            first="//window float",
        )
        return self.desk.wait(lambda: self.desk.js("window.__r ?? null", first="//window float"), 10)

    def dictate(self):
        self.front()
        self.tell("float_press", action="dictate")
        time.sleep(0.9)
        self.tell("float_press", action="dictate")


WORDS = "Hello, my name is Cassie."
with Run("typing", WORDS) as run:
    run.dictate()
    check("the words are typed", until(lambda: read("text") == WORDS, 5), read("text"))
    time.sleep(1.2)
    run.dictate()
    twice = f"{WORDS} {WORDS}"
    check("a second text does not stick to the first", until(lambda: read("text") == twice, 5), read("text"))
    time.sleep(1.2)
    (home / "order").write_text(f"{WORDS} Hello, my name is kasi.")
    offered = until(lambda: run.tell("float_ready")[1]["form"] == "learn", 6)
    check("a corrected name is offered", offered, str(run.tell("float_ready")[1].get("learn")))
    check("nothing was sent", read("sent") == "")

with Run("sending", WORDS, autoSend=True) as run:
    for n in (1, 2):
        run.dictate()
        sent = "\n--\n".join([WORDS] * n)
        check(f"text {n} is sent by itself", until(lambda: read("sent") == sent, 5), read("sent"))
        time.sleep(0.5)
    check("the field is empty then", read("text") == "")

print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
