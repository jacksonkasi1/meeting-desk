"""Pictures of every screen in the real app, at each supported size and theme,
with a check for content that is cut off or overflows.

Usage: python3 tests/e2e/screens.py <installed-models> <meeting.wav> <pictures> [light|dark]

Build first: pnpm build:test-app
Records a minute or two from the default microphone and deletes it.
Not pictured: importing, which begins with a macOS file dialog, and states that
need another Mac or a fault. tests/ui/screenshots.mjs has those.
"""

import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

from desk import Desk

SIZES = [(900, 600), (1280, 800), (1440, 900), (1728, 1117)]

# Controls outside the window that no scrolling reaches, text cut off without
# an ellipsis, and sideways scrolling.
PROBLEMS = """
(() => {
  const out = [];
  if (document.documentElement.scrollWidth > innerWidth) out.push('page scrolls sideways');
  const page = getComputedStyle(document.documentElement);
  const dark = document.documentElement.classList.contains('dark');
  if ((parseInt(page.backgroundColor.match(/[0-9]+/)) < 128) !== dark) out.push('page background does not match the theme');
  const scrolls = (e) => { for (let p = e.parentElement; p; p = p.parentElement) if (/auto|scroll/.test(getComputedStyle(p).overflowY + getComputedStyle(p).overflowX)) return true; return false; };
  for (const e of document.querySelectorAll('button,input,a,h1,h2,p,[role=combobox]')) {
    const r = e.getBoundingClientRect(), s = getComputedStyle(e);
    if (!r.width || s.visibility === 'hidden' || e.closest('.sr-only,[aria-hidden=true]')) continue;
    const name = (e.getAttribute('aria-label') || e.innerText || e.tagName).trim().slice(0, 40);
    if ((r.right > innerWidth + 1 || r.left < -1 || r.bottom > innerHeight + 1) && !scrolls(e)) out.push('outside: ' + name);
    if (e.tagName !== 'INPUT' && e.scrollWidth > e.clientWidth + 2 && s.overflowX !== 'visible' && s.textOverflow !== 'ellipsis') out.push('cut off: ' + name);
  }
  return out;
})()
"""

models, audio, pictures = (pathlib.Path(p).resolve() for p in sys.argv[1:4])
themes = sys.argv[4:] or ["light", "dark"]
home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-screens-"))
data = home / "data"
data.mkdir()
subprocess.run(["cp", "-Rc", models, data / "models"], check=True)
shutil.copy(audio, home / "Board review.wav")
problems = 0
d = Desk(data)


def slug(text):
    return "-".join("".join(c if c.isalnum() else " " for c in text.lower()).split())


def dialog_closed():
    def closed():
        return not d.js("!!document.querySelector('[role=dialog],[role=alertdialog],[role=menu]')")
    d.wait(closed, 5, "still open")


def menu(name, picture):
    d.click(name)
    d.wait(lambda: d.js("!!document.querySelector('[role=menu]')"), 5, f"{name} did not open")
    yield picture
    d.key("Escape")
    dialog_closed()


def nothing_yet():
    d.click("Meetings")
    yield "meetings-empty"


def while_busy():
    """While one meeting is recorded and another waits."""
    d.click("Meetings")
    yield "meetings-recording"
    d.click("Microphone check", "nav button")
    d.wait(lambda: "Stop Recording" in d.text(), 5)
    yield "recording"
    d.open_setup()
    yield "recording-setup"
    d.click("Advanced", "[role=dialog] button")
    yield "recording-setup-advanced"
    d.key("Escape")
    dialog_closed()
    d.open_progress()
    yield "in-progress"


def meetings():
    d.click("Meetings")
    d.wait(lambda: "Board review" in d.text(), 5)
    yield "meetings"
    d.click("Board", "nav button")
    yield "folder"
    d.click("Meetings", "nav button")
    d.click("Hide sidebar")
    yield "sidebar-hidden"
    d.click("Show sidebar")
    yield from menu("Filter", "meetings-filter")
    yield from menu("More actions for Board review", "meetings-more")


def transcript():
    d.click("Board review", "main button")
    d.wait(lambda: "Speaker 1" in d.text(), 5)
    yield "transcript"
    d.click("Find in transcript", "button")
    d.type("Search transcript", "report")
    d.wait(lambda: "1 of" in d.text(), 5, "no search results")
    yield "transcript-search"
    d.click("Done")
    yield from menu("More actions", "transcript-more")
    d.click("Finish Review")
    yield "finish-review"
    d.click("Cancel", "[role=alertdialog] button")
    dialog_closed()
    d.more("Edit Speakers")
    yield "speakers"
    d.click("Close")
    dialog_closed()


def ai_models():
    d.click("AI Models")
    d.wait(lambda: "Whisper" in d.text(), 5)
    yield "models"
    # In use, installed and not installed.
    firsts = d.js("[...document.querySelectorAll('main section')].map((s) => s.querySelector('li [data-nav-item]')?.innerText.trim()).filter(Boolean)")
    for name in firsts:
        d.click(name, "main button")
        d.wait(lambda: "Technical details" in d.row_text(name), 5, f"{name} did not open")
        yield f"models-{slug(name)}"
    d.click("Technical details", row=firsts[-1])
    yield "models-technical-details"
    for tab in ("Speakers", "Summaries and Assistant", "Search"):
        d.click(tab, "[role=tab]")
        yield f"models-{slug(tab)}"


def settings():
    d.click("Settings")
    tabs = d.js("[...document.querySelectorAll('[role=tab]')].map((t) => t.innerText.trim())") or []
    for tab in tabs:
        d.click(tab, "[role=tab]")
        time.sleep(0.5)
        yield f"settings-{slug(tab)}"
        if d.js("!!__t.find('Advanced', 'main button')"):
            d.click("Advanced", "main button")
            yield f"settings-{slug(tab)}-advanced"


def help_():
    d.click("Help")
    yield "help"
    d.click("Keyboard shortcuts")
    yield "help-shortcuts"
    d.click("Close")
    dialog_closed()


def everything():
    for part in (meetings, transcript, ai_models, settings, help_):
        yield from part()


def set_settings(**changes):
    ok, answer = d.call("update_settings", settings={**d.call("get_settings")[1], **changes})
    if not ok:
        raise RuntimeError(f"settings were not saved: {answer}")


def take(screens):
    """Pictures the screens at each size in each theme, and reports problems."""
    found = 0
    for theme in themes:
        set_settings(appearance=theme)
        for width, height in SIZES:
            folder = pictures / f"{width}x{height}-{theme}"
            folder.mkdir(parents=True, exist_ok=True)
            d.size(width, height)
            inner = d.js("[innerWidth, innerHeight]")
            if inner != [width, height]:
                print(f"note: {width}x{height} became {inner[0]}x{inner[1]}")
            for name in screens():
                d.shot(folder / f"{name}.png")
                for p in d.js(PROBLEMS):
                    found += 1
                    print(f"{width}x{height} {theme} {name}: {p}")
    return found


def transcribed():
    states = [job["state"] for job in d.call("list_jobs")[1]]
    if any(state in ("failed", "cancelled") for state in states):
        raise RuntimeError(f"not transcribed: {states}")
    return states and all(state == "completed" for state in states)


try:
    d.start()
    problems += take(nothing_yet)
    ok, board = d.call("import_audio", path=str(home / "Board review.wav"), language=None, separateChannels=False)
    if not ok:
        raise RuntimeError(f"not imported: {board}")
    d.wait(transcribed, 240, "not transcribed")
    folder = d.call("create_folder", name="Board")[1]
    d.call("set_meeting_folder", meetingId=board["id"], folderId=folder["id"])

    # The meeting waits for as long as the recording lasts, so nothing changes
    # between the pictures.
    set_settings(processWhileRecording=False)
    recording = d.start_recording("Microphone check")
    d.call("transcribe_again", meetingId=board["id"])
    problems += take(while_busy)
    d.call("stop_recording")
    d.call("trash_meeting", id=recording["meetingId"])
    d.call("delete_trashed", ids=[recording["meetingId"]])
    d.wait(transcribed, 240, "not transcribed again")

    problems += take(everything)
    print(f"{problems} problems")
finally:
    if d.process and d.process.poll() is None:
        d.quit()
    shutil.rmtree(home, ignore_errors=True)
sys.exit(1 if problems else 0)
