"""What a person teaches dictation: voice shortcuts, corrected words and the
history, through the settings of the real app, and after it was opened again.

Usage: python3 tests/e2e/dictation_words.py [folder for pictures]

Needs no models and no microphone. Nothing is typed into other apps.
"""

import pathlib
import sys
import tempfile

from desk import Desk

pictures = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None
results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-words-"))
d = Desk(home / "data")
settings = lambda: d.call("get_settings")[1]


def change(**changes):
    return d.call("update_settings", settings={**settings(), **changes})


def picture(name):
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
        d.shot(pictures / f"{name}.png")


try:
    d.start()
    first = settings()
    check("nothing is kept or sent unless a person chooses it", not first["writing"]["sendByVoice"] and not first["dictationHistory"], str(first["writing"]))

    d.click("Settings")
    d.click("Dictation")
    d.click("Add Shortcut")
    d.type("When I say", "my office address")
    d.type("Write this", "12 Lake Road\nChennai")
    d.click("Add", "[role=dialog] button[type=submit]")
    d.wait(lambda: settings()["voiceShortcuts"], 5, "the shortcut was not saved")
    check("a voice shortcut is added in the settings", settings()["voiceShortcuts"] == [{"say": "my office address", "write": "12 Lake Road\nChennai"}])
    picture("voice-shortcut")

    ok, word = d.call("corrected_word", before="Please ask Kartik about it.", after="Please ask Karthik about it.")
    check("a corrected name is offered", ok and word and word["write"] == "Karthik", str(word))
    ok, word = d.call("corrected_word", before="Please ask him today.", after="Never mind, I did it myself.")
    check("a rewritten sentence is not", ok and word is None, str(word))
    change(learnWords=False)
    check("nor anything once it is turned off", d.call("corrected_word", before="Ask Kartik.", after="Ask Karthik.")[1] is None)

    check("the history is empty", d.call("list_dictations", query=None) == [True, []])
    check("running apps can be chosen for a style", d.call("running_apps")[0])

    d.quit()
    d.start()
    check("all of it is there after opening the app again", len(settings()["voiceShortcuts"]) == 1 and not settings()["learnWords"])
finally:
    d.quit()

print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
