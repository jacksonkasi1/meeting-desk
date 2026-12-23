"""Makes the test meetings from macOS voices, so no real person's speech is
stored. Each NAME.wav has a NAME.ref: start, end, speaker, text.

Usage: python3 tests/fixtures/make.py <folder> [calls]

With `calls` only the calls are made: NAME.wav is the microphone and
NAME.computer.wav what the Mac played.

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


# "me" sits at the Mac, everyone else is heard through it. Some lines overlap.
CALL = [
    ("friend", "FRIEND", "Hello, can you hear me now? I just joined from the browser.", 0.5),
    ("me", "ME", "Yes, I can hear you very well. How was your trip to Chennai?", 0.4),
    ("friend", "FRIEND", "It was good. The trains were late, but we met everybody we wanted to meet.", -0.8),
    ("me", "ME", "That is nice to hear.", 0.5),
    ("friend", "FRIEND", "They want to see the new application next week, before the board decides anything.", 0.6),
    ("me", "ME", "Then I will finish the last screens tomorrow and send you the installer.", 0.5),
    ("friend", "FRIEND", "Please also write a short guide. Nobody there has used something like this before.", 0.3),
    ("me", "ME", "Okay.", 0.6),
    ("friend", "FRIEND", "And please ask your manager about the budget, because they will certainly ask me.", 0.4),
    ("me", "ME", "I already did. We can spend about two thousand this month, and more in February.", -1.0),
    ("friend", "FRIEND", "Perfect, that is more than I expected.", 0.6),
    ("me", "ME", "Let us talk again on Friday morning, when both things are ready.", 0.5),
]


def in_a_room(samples, delay_ms, gain):
    """What a microphone hears of a loudspeaker: later, quieter, with echoes."""
    out = [0.0] * len(samples)
    rng = random.Random(5)
    paths = [(0, 1.0)] + [(rng.uniform(4, 220), 0) for _ in range(40)]
    for ms, share in paths:
        share = share or rng.choice((-1, 1)) * 0.35 * 10 ** (-ms / 110)
        shift = int((delay_ms + ms) * RATE / 1000)
        for i in range(shift, len(samples)):
            out[i] += samples[i - shift] * share * gain
    return out


def make_call(folder, name, me, friend, loudspeakers=0.0, delay_ms=70, times=2):
    room, played, ref, at = [], [], [], RATE // 2
    length = lambda n: [s.extend([0] * (n - len(s))) for s in (room, played) if len(s) < n]
    for who, _, text, gap in CALL * times:
        clip = speech(me if who == "me" else friend, text, folder)
        length(at + len(clip) + RATE)
        side = room if who == "me" else played
        for i, s in enumerate(clip):
            side[at + i] += s
        ref.append(f"{at / RATE:.2f}\t{(at + len(clip)) / RATE:.2f}\t{who}\t{text}")
        at += len(clip) + int(gap * RATE)
    echo = in_a_room(played, delay_ms, loudspeakers) if loudspeakers else [0] * len(room)
    rng = random.Random(2)
    limit = lambda s: max(-32768, min(32767, int(s)))
    write(folder, name, array("h", (limit(0.5 * m + e + rng.gauss(0, 25)) for m, e in zip(room, echo))))
    write(folder, f"{name}.computer", array("h", map(limit, played)))
    (folder / f"{name}.ref").write_text("\n".join(ref))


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
SAM, DAN = "Samantha", "Daniel (English (UK))"
AMAN, RISHI = "Aman (English (India))", "Rishi (English (India))"
make_call(folder, "call-headphones", DAN, SAM)
make_call(folder, "call-loudspeakers", DAN, SAM, loudspeakers=0.25)
make_call(folder, "call-very-loud", SAM, DAN, loudspeakers=0.7, delay_ms=30)
make_call(folder, "call-wireless-speaker", AMAN, SAM, loudspeakers=0.3, delay_ms=280)
make_call(folder, "call-alike", AMAN, RISHI, loudspeakers=0.25)
make_call(folder, "call-same-voice", RISHI, RISHI)
if sys.argv[2:] == ["calls"]:
    sys.exit()
board = make(folder, "board", BOARD)
make(folder, "languages", LANGUAGES)
make(folder, "one", ONE)
make(folder, "hard", HARD)
make(folder, "noisy", BOARD, noise=250)
for minutes in (30, 60, 120):
    need = minutes * 60 * RATE
    long = array("h", board * (need // len(board) + 1))[:need]
    write(folder, f"m{minutes}", long)
