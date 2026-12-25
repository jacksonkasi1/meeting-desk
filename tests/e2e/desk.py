"""Operates a dev-harness build of Meeting Desk through its real window."""

import json
import os
import pathlib
import shutil
import signal
import subprocess
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
APP = ROOT / "target/debug/bundle/macos/Meeting Desk.app/Contents/MacOS/meeting-desk"

# macOS stops animations while the window is covered, so a menu would wait for
# the end of its closing one for ever. The tests run without them.
HELPERS = """
const still = new CSSStyleSheet();
still.replaceSync('* { animation: none !important; transition: none !important; }');
document.adoptedStyleSheets = [...document.adoptedStyleSheets, still];
window.__t = {
  shown: (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; },
  name: (e) => (e.getAttribute('aria-label') || e.labels?.[0]?.innerText || e.innerText || e.placeholder || '').trim(),
  find: (name, role, row) => {
    const sel = role || 'button,a,input,textarea,[role]';
    const all = [...(row ? __t.row(row) : document)?.querySelectorAll(sel) ?? []].filter(__t.shown);
    return all.find((e) => __t.name(e) === name) || all.find((e) => __t.name(e).includes(name));
  },
  row: (name) => __t.find(name, 'li button')?.closest('li'),
  work: () => [...document.querySelectorAll('nav button')].find((e) =>
    /waiting|Preparing audio|Transcribing|Identifying speakers|Matching words/.test(e.innerText)),
  press: (e) => {
    e.scrollIntoView({ block: 'nearest' });
    const o = { bubbles: true, cancelable: true, button: 0, pointerType: 'mouse', isPrimary: true };
    e.dispatchEvent(new PointerEvent('pointerdown', o));
    e.dispatchEvent(new MouseEvent('mousedown', o));
    e.focus();
    e.dispatchEvent(new PointerEvent('pointerup', o));
    e.dispatchEvent(new MouseEvent('mouseup', o));
    e.click();
  },
  type: (e, text) => {
    e.focus();
    const proto = e.tagName === 'TEXTAREA' ? HTMLTextAreaElement : HTMLInputElement;
    Object.getOwnPropertyDescriptor(proto.prototype, 'value').set.call(e, text);
    e.dispatchEvent(new Event('input', { bubbles: true }));
  },
};
"""


class Desk:
    def __init__(self, data, env=None):
        self.data = pathlib.Path(data)
        self.drive = self.data / "drive"
        self.drive.mkdir(parents=True, exist_ok=True)
        self.env = env or {}
        self.process = None

    def start(self):
        env = {**os.environ, "MEETING_DESK_DATA_DIR": str(self.data), **self.env}
        self.log = open(self.data.parent / f"{self.data.name}.log", "ab")
        self.process = subprocess.Popen([APP], env=env, stdout=self.log, stderr=self.log)
        # A script that arrives before the page has loaded is never answered.
        self.wait(self.ready, 30)
        self.wait(lambda: "Settings" in self.text(), 30)
        # Data without a meeting or a model starts in the guided setup, which these tests are not about.
        if self.js("!!__t.find('Skip Setup', 'button')"):
            self.click("Skip Setup", "button")
            self.wait(lambda: not self.js("!!__t.find('Skip Setup', 'button')"), 5, "the setup did not close")
        return self

    def ready(self, window="main"):
        try:
            return self.js("document.readyState", f"//window {window}", timeout=2) == "complete"
        except TimeoutError:
            return False

    def js(self, code, first="", timeout=30):
        out = self.drive / "out.json"
        out.unlink(missing_ok=True)
        tmp = self.drive / "in.tmp"
        tmp.write_text(first + "\nif (!window.__t) {" + HELPERS + "}\n" + code)
        tmp.rename(self.drive / "in.js")
        end = time.time() + timeout
        while not out.exists():
            if time.time() > end:
                raise TimeoutError("the window did not answer")
            time.sleep(0.02)
        took = time.time() - end + timeout
        if took > 3:
            print(f"     the window took {took:.1f} s to answer", flush=True)
        raw = out.read_text()
        return json.loads(raw) if raw else None

    def call(self, command, **args):
        """Runs a backend command and returns (ok, value)."""
        self.js(
            "window.__r = undefined; window.__TAURI_INTERNALS__.invoke("
            f"{json.dumps(command)}, {json.dumps(args)})"
            ".then((v) => { window.__r = [true, v ?? null]; }, (e) => { window.__r = [false, e]; }); 0"
        )
        return self.wait(lambda: self.js("window.__r ?? null"), 60)

    def text(self):
        return self.js("document.body.innerText") or ""

    def click(self, name, role=None, wait=5, row=None):
        """Presses a control by its name; `row` is the name of the list item it is in."""
        self.press(f"__t.find({json.dumps(name)}, {json.dumps(role)}, {json.dumps(row)})", repr(name), wait)

    def press(self, find, what, wait=5):
        self.wait(lambda: self.js(f"!!{find}"), wait, f"no control named {what}")
        self.js(f"__t.press({find}); 0")
        time.sleep(0.25)

    def row_text(self, name):
        return self.js(f"__t.row({json.dumps(name)})?.innerText") or ""

    def heading(self, text):
        return self.js(f"[...document.querySelectorAll('h1')].some((e) => e.innerText.trim() === {json.dumps(text)})")

    def open_progress(self):
        """Opens the list of work through the card that the sidebar shows meanwhile."""
        self.press("__t.work()", "for work in progress")
        self.wait(lambda: self.heading("In progress"), 5, "the work in progress did not open")

    def start_recording(self, title):
        """One click records from the microphones chosen before; returns the status."""
        self.click("Start Recording", "main button")
        self.wait(lambda: self.js("!!document.querySelector('[role=timer]')"), 15, "recording did not start")
        self.click(". Rename", "main button")
        self.js(f"__t.type(document.activeElement, {json.dumps(title)}); 0")
        self.key("Enter")
        named = lambda: (self.call("recording_status")[1] or {}).get("title") == title
        self.wait(named, 5, "the recording was not renamed")
        return self.call("recording_status")[1]

    def more(self, action):
        """An action in the "…" menu of the open meeting."""
        self.click("More actions", "main header button")
        self.click(action, "[role=menuitem]")

    def open_setup(self):
        """Opens what can be changed while recording."""
        self.click("Microphone and language: ", "main button")
        self.wait(lambda: self.js("!!document.querySelector('[role=dialog]')"), 5, "the choices did not open")

    def type(self, name, text):
        self.js(f"__t.type(__t.find({json.dumps(name)}, 'input,textarea'), {json.dumps(text)}); 0")
        time.sleep(0.25)

    def key(self, key, **mods):
        opts = json.dumps({"key": key, "bubbles": True, "cancelable": True, **mods})
        self.js(f"(document.activeElement || document.body).dispatchEvent(new KeyboardEvent('keydown', {opts})); 0")
        time.sleep(0.2)

    def terminate(self):
        """Cmd+Q, without waiting for an answer."""
        self.send("//terminate")

    def drop(self, *paths):
        """Drops files or folders on the window."""
        self.send("\n".join(["//drop", *map(str, paths)]))
        # The next script would take its place before the app has read it.
        while (self.drive / "in.js").exists():
            time.sleep(0.02)

    def send(self, order):
        """An order that the window does not answer."""
        tmp = self.drive / "in.tmp"
        tmp.write_text(order)
        tmp.rename(self.drive / "in.js")

    def size(self, width, height):
        self.js("0", f"//size {width} {height}")
        time.sleep(0.4)

    def wait(self, check, seconds, what="timed out"):
        end = time.time() + seconds
        while True:
            value = check()
            if value:
                return value
            if time.time() > end:
                seen = self.js("(document.hasFocus() ? 'in front: ' : 'behind: ') + document.body.innerText.slice(0, 300)")
                raise TimeoutError(f"{what}; on screen, {seen!r}")
            time.sleep(0.1)

    def shot(self, path):
        time.sleep(0.3)
        out = self.drive / "shot.png"
        out.unlink(missing_ok=True)
        self.send("//shot")
        self.wait(out.exists, 10, "no picture")
        shutil.copy(out, path)

    def quit(self):
        self.process.send_signal(signal.SIGTERM)
        self.process.wait(20)

    def crash(self):
        self.process.kill()
        self.process.wait()
