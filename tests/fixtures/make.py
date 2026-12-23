"""Makes the test meetings from macOS voices, so no real person's speech is
stored. Each NAME.wav has a NAME.ref: start, end, speaker, text.

Usage: python3 tests/fixtures/make.py <folder>

Synthetic voices show that the pipeline works. They say little about accuracy
with real people in a room.
"""

import pathlib
import random
import subprocess
import sys
import wave
from array import array

RATE = 16000

BOARD = [
    ("dan", "Daniel (English (UK))", "Good morning everyone. Can we complete the quarterly risk report today?", 0.6),
    ("sam", "Samantha", "Yes, I will complete my section before four o'clock this afternoon.", 0.5),
    ("aman", "Aman (English (India))", "I still need the loan portfolio numbers from the Chennai branch.", 0.4),
    ("dan", "Daniel (English (UK))", "How are we going to classify the forty two applications that are still pending?", 0.7),
    ("sam", "Samantha", "We can review them individually, and escalate anything above ten lakh rupees.", 0.5),
    ("aman", "Aman (English (India))", "I agree. The new policy takes effect on the first of January.", 3.0),
    ("lekha", "Lekha (Hindi (India))", "नमस्ते, कृपया मुझे आज शाम तक रिपोर्ट भेज दीजिए।", 0.8),
    ("aman", "Aman (English (India))", "Certainly, I will send you the report this evening.", 0.5),
    ("dan", "Daniel (English (UK))", "Okay, please update me when that is done. Let us move to the audit findings.", 0.5),
    ("sam", "Samantha", "The auditors raised three findings about access control, and two are already closed.", 0.6),
    ("dan", "Daniel (English (UK))", "Who owns the remaining one, and what is the deadline?", 0.4),
    ("aman", "Aman (English (India))", "I own it. The deadline is the fifteenth of next month.", 0.5),
]

LANGUAGES = [
    ("rishi", "Rishi (English (India))", "Good morning. Shall we begin with the branch report?", 0.8),
    ("vani", "Vani (Tamil (India))", "வணக்கம். இன்று மாலைக்குள் அறிக்கையை அனுப்பி விடுகிறேன்.", 0.9),
    ("lekha", "Lekha (Hindi (India))", "ठीक है, हम अगले सोमवार को फिर से मिलेंगे।", 0.9),
    ("rishi", "Rishi (English (India))", "Thank you. Please keep the customer list confidential.", 0.8),
    ("lekha", "Lekha (Hindi (India))", "हमें loan approval की पूरी report कल तक चाहिए।", 0.9),
    ("vani", "Vani (Tamil (India))", "இந்த loan application இன்னும் approve ஆகவில்லை.", 0.9),
    ("rishi", "Rishi (English (India))", "Understood. I will follow up with the credit team tomorrow.", 0.8),
    ("vani", "Vani (Tamil (India))", "அடுத்த கூட்டம் வெள்ளிக்கிழமை காலை பத்து மணிக்கு நடைபெறும்.", 0.6),
]

ONE = [
    ("sam", "Samantha", "This is a short note about the vault inspection.", 1.5),
    ("sam", "Samantha", "Everything was in order, and both keys were present.", 1.0),
]

# A long silence, then someone returns; quiet speech; two people at once.
HARD = [
    ("dan", "Daniel (English (UK))", "Let us start with the security review of the main branch.", 0.6),
    ("sam", "Samantha", "The cameras were replaced last week, and the alarm was tested twice.", 45.0),
    ("dan", "Daniel (English (UK))", "Sorry for the wait. I had to take a call from the regional office.", 0.7),
    ("sam!quiet", "Samantha", "No problem. We were just checking the visitor register.", 0.8),
    ("dan", "Daniel (English (UK))", "Good. Then we only need to agree on the date of the next inspection.", -1.4),
    ("sam", "Samantha", "I would suggest the second week of February for that inspection.", 0.8),
]


def speech(voice, text, folder):
    clip = folder / "clip.wav"
    subprocess.run(["say", "-v", voice, "-o", clip, f"--data-format=LEI16@{RATE}", text], check=True)
    with wave.open(str(clip)) as w:
        samples = array("h", w.readframes(w.getnframes()))
    clip.unlink()
    return samples


def write(folder, name, samples):
    with wave.open(str(folder / f"{name}.wav"), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(samples.tobytes())
    print(f"{name}: {len(samples) / RATE:.0f} s")


def make(folder, name, lines, noise=0):
    out, ref, at = array("h", [0]) * (RATE // 2), [], RATE // 2
    for who, voice, text, gap in lines:
        who, _, quiet = who.partition("!")
        clip = speech(voice, text, folder)
        if quiet:
            clip = array("h", (s // 10 for s in clip))
        if len(out) < at + len(clip):
            out.extend(array("h", [0]) * (at + len(clip) - len(out)))
        for i, s in enumerate(clip):
            out[at + i] = max(-32768, min(32767, out[at + i] + s))
        ref.append(f"{at / RATE:.2f}\t{(at + len(clip)) / RATE:.2f}\t{who}\t{text}")
        at += len(clip) + int(gap * RATE)
    out.extend(array("h", [0]) * max(0, at - len(out)))
    if noise:
        rng = random.Random(1)
        out = array("h", (max(-32768, min(32767, s + int(rng.gauss(0, noise)))) for s in out))
    write(folder, name, out)
    (folder / f"{name}.ref").write_text("\n".join(ref))
    return out


folder = pathlib.Path(sys.argv[1])
folder.mkdir(parents=True, exist_ok=True)
board = make(folder, "board", BOARD)
make(folder, "languages", LANGUAGES)
make(folder, "one", ONE)
make(folder, "hard", HARD)
make(folder, "noisy", BOARD, noise=250)
for minutes in (30, 60, 120):
    need = minutes * 60 * RATE
    long = array("h", board * (need // len(board) + 1))[:need]
    write(folder, f"m{minutes}", long)
