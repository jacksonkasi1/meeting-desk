"""Folders, the Trash, the dictionary and other AI apps in the real app: what is
kept over a restart, and what the bundled MCP helper may see and change.

Usage: python3 tests/e2e/library.py [folder for pictures]

Needs no models and no microphone.
"""

import json
import math
import pathlib
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import wave

from desk import APP, Desk

results = []


def check(name, passed, detail=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + name + (f"  ({detail})" if detail else ""), flush=True)


home = pathlib.Path(tempfile.mkdtemp(prefix="meeting-desk-library-"))
pictures = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None
data = home / "data"
d = Desk(data)


def ask(command, **args):
    ok, value = d.call(command, **args)
    if not ok:
        raise SystemExit(f"{command}: {value}")
    return value


def picture(name):
    if not pictures:
        return
    pictures.mkdir(parents=True, exist_ok=True)
    shot = d.drive / "shot.png"
    shot.unlink(missing_ok=True)
    tmp = d.drive / "in.tmp"
    tmp.write_text("//shot")
    tmp.rename(d.drive / "in.js")
    try:
        d.wait(shot.exists, 5, "no picture")
        shutil.copy(shot, pictures / f"{name}.png")
    except Exception as e:
        print(f"     {name}: {e}", flush=True)


def tone(name):
    path = home / f"{name}.wav"
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1), w.setsampwidth(2), w.setframerate(16000)
        w.writeframes(b"".join(struct.pack("<h", int(6000 * math.sin(i / 8))) for i in range(32000)))
    return str(path)


class Helper:
    """The program an AI app starts, spoken to as that app would."""

    def __init__(self):
        self.p = subprocess.Popen(
            [APP.parent / "meeting-desk-mcp", data / "ai-apps/socket"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        self.id = 0

    def send(self, method, params=None, answered=True):
        message = {"jsonrpc": "2.0", "method": method, "params": params or {}}
        if answered:
            self.id += 1
            message["id"] = self.id
        self.p.stdin.write(json.dumps(message) + "\n")
        self.p.stdin.flush()
        while answered:
            line = self.p.stdout.readline()
            if not line:
                return None
            reply = json.loads(line)
            if reply.get("id") == self.id:
                return reply

    def hello(self):
        about = {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "Test app", "version": "1"}}
        reply = self.send("initialize", about)
        if reply and "result" in reply:
            self.send("notifications/initialized", answered=False)
        return reply

    def tool(self, name, /, **args):
        reply = self.send("tools/call", {"name": name, "arguments": args})
        failed = reply is None or "error" in reply or reply["result"].get("isError", False)
        return not failed, json.dumps(reply, ensure_ascii=False)

    def close(self):
        self.p.stdin.close()
        try:
            self.p.wait(5)
        except subprocess.TimeoutExpired:
            self.p.kill()


try:
    d.start()
    first = ask("import_audio", path=tone("Budget talk"), language=None, separateChannels=False)
    second = ask("import_audio", path=tone("Secret plan"), language=None, separateChannels=False)
    settled = lambda: all(j["state"] in ("failed", "cancelled", "interrupted", "completed") for j in ask("list_jobs"))
    d.wait(settled, 30, "the imports did not end")

    folder = ask("create_folder", name="Finance")
    ask("set_folder_look", id=folder["id"], icon="target", color="purple")
    ask("set_meeting_folder", meetingId=first["id"], folderId=folder["id"])
    d.wait(lambda: d.js("!!__t.find('Finance', 'nav button')"), 5, "the folder is not in the sidebar")
    check("a new folder is in the sidebar", True)

    settings = ask("get_settings")
    settings["dictionary"] = [{"heard": "cube a flow", "write": "Kubeflow"}]
    ask("update_settings", settings=settings)

    # The Trash, as a person uses it.
    ask("trash_meeting", id=second["id"])
    d.click("Meetings", "nav button")
    d.wait(lambda: "Secret plan" not in d.js("document.querySelector('main').innerText"), 5, "it is still listed")
    d.click("Trash", "nav button")
    d.wait(lambda: "Secret plan" in d.js("document.querySelector('main').innerText"), 5, "it is not in the Trash")
    check("a deleted meeting is only in the Trash", "30 days left" in d.text())
    picture("trash")

    # Other AI apps: nothing before a person allows it.
    check("no socket while access is off", not (data / "ai-apps/socket").exists())
    ask("set_ai_apps_access", access={"read": True, "change": False})
    info = ask("ai_apps_info")
    check("Settings name the bundled helper", str(APP.parent / "meeting-desk-mcp") in info["command"], info["command"][:60])
    app = Helper()
    hello = app.hello()
    check("an AI app connects through the helper", hello and "result" in hello, str(hello)[:160])
    ok, listed = app.tool("list_meetings")
    check("it reads the meetings, not those in the Trash", ok and "Budget talk" in listed and "Secret plan" not in listed)
    ok, _ = app.tool("create_folder", name="Not allowed")
    check("it changes nothing without the second switch", not ok and len(ask("list_folders")) == 1)
    check("Settings show the connected app", any(a["name"].startswith("Test app") for a in ask("ai_apps_info")["connected"]))
    ask("set_ai_apps_access", access={"read": True, "change": True})
    ok, said = app.tool("create_folder", name="From the app")
    check("with it, it makes a folder", ok and any(f["name"] == "From the app" for f in ask("list_folders")), said[:120])
    d.wait(lambda: d.js("!!__t.find('From the app', 'nav button')"), 5, "the window does not show it")
    d.click("Settings", "nav button")
    d.click("AI apps", "[role=tab]")
    picture("ai-apps")
    ask("set_ai_apps_access", access={"read": False, "change": False})
    ok, _ = app.tool("list_meetings")
    check("switching off ends it at once", not ok and not (data / "ai-apps/socket").exists())
    app.close()

    # Everything is there after a restart.
    d.quit()
    d.start()
    look = next(f for f in ask("list_folders") if f["name"] == "Finance")
    check("the look of a folder is kept", (look["icon"], look["color"], look["meetingCount"]) == ("target", "purple", 1), look)
    check("the dictionary is kept", ask("get_settings")["dictionary"] == [{"heard": "cube a flow", "write": "Kubeflow"}])
    check("AI apps stay off", not ask("get_settings")["aiApps"]["read"])
    check("the Trash is kept", [t["meeting"]["title"] for t in ask("list_trash")] == ["Secret plan"])
    d.click("Trash", "nav button")
    d.click("Restore Secret plan", "main button")
    d.wait(lambda: not ask("list_trash"), 5, "it was not restored")
    check("a meeting comes back", "Secret plan" in json.dumps(ask("list_meetings", query={})))
    ask("trash_meeting", id=second["id"])
    ask("delete_trashed", ids=[second["id"]])
    check("deleting forever leaves nothing", not ask("list_trash"))
finally:
    d.quit()
    time.sleep(0.5)
    shutil.rmtree(home, ignore_errors=True)

print(f"{sum(results)} of {len(results)} passed")
sys.exit(0 if results and all(results) else 1)
