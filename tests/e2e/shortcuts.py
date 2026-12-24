"""Changing a shortcut with a real click and real keys, as macOS sends them.
A page cannot imitate them: a clicked button does not get the keyboard.

Usage: python3 tests/e2e/shortcuts.py

Needs no models and no microphone. The keys go to the test's window only.
"""

import pathlib
import shutil
import sys
import tempfile
import time

from desk import Desk

results = []
home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-keys-"))
d = Desk(home / "data")
floating = lambda: d.call("get_settings")[1]["floating"]


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


def send(line):
    tmp = d.drive / "in.tmp"
    tmp.write_text(line)
    tmp.rename(d.drive / "in.js")
    time.sleep(0.25)


def click(name):
    find = f"[...document.querySelectorAll('button')].find((b) => (b.ariaLabel || '').startsWith('{name} shortcut'))"
    d.wait(lambda: d.js(f"!!{find}"), 5, f"no {name}")
    x, y = d.js(f"(() => {{ const b = {find}; b.scrollIntoView({{ block: 'center' }}); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }})()")
    send(f"//click {x} {y}")
    d.wait(lambda: "Esc cancels" in d.text(), 5, "it does not wait for keys")


def becomes(field, wanted):
    d.wait(lambda: floating()[field] == wanted, 5, f"{field} is {floating()[field]}")


try:
    d.start()
    d.click("Settings", "nav button")
    click("Notetaker")
    focused = d.js("document.activeElement?.tagName")
    send("//key 45 option shift n")
    becomes("notetaker", {"kind": "keys", "modifiers": ["option", "shift"], "code": 45})
    check("several keys together", True, f"the keyboard was on {focused}")
    click("Quick Notes")
    send("//key 97 F6")
    becomes("quickNotes", {"kind": "keys", "modifiers": [], "code": 97})
    check("one function key", True)
    click("Dictate")
    send("//key 61 option")
    send("//key 61")
    becomes("dictate", {"kind": "modifier", "key": "right_option"})
    check("one key alone, tapped", True)
    click("Dictate")
    send("//key 2 command shift d")
    becomes("dictate", {"kind": "keys", "modifiers": ["shift", "command"], "code": 2})
    check("command with shift", True)
    click("Dictate")
    send("//key 45 option shift n")
    check("one in use is refused", "You use this for Notetaker." in d.text())
    send("//key 53 Escape")
    check("Esc leaves it as it was", "Esc cancels" not in d.text() and floating()["dictate"]["code"] == 2)
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if all(results) else 1)
