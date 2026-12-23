"""Compares `bench --text` output with a fixture's .ref file.

Usage: bench ... --text | python3 tests/fixtures/score.py <name.ref>

Reports word errors (character errors for Hindi and Tamil), whether each line
kept its own script, and whether each speaker kept one label.
"""

import pathlib
import re
import sys
import unicodedata

NUMBERS = {"four": "4", "forty two": "42", "ten": "10", "first": "1st", "fifteenth": "15th"}


def words(text, indic):
    text = unicodedata.normalize("NFC", text).lower()
    for word, digits in NUMBERS.items():
        text = re.sub(rf"\b{word}\b", digits, text)
    text = "".join(c if c.isalnum() or unicodedata.category(c).startswith("M") else " " for c in text)
    return list(text.replace(" ", "")) if indic else text.split()


def errors(a, b):
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        previous, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            previous, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, previous + (x != y))
    return row[-1]


def script(text):
    return "hi" if re.search("[ऀ-ॿ]", text) else "ta" if re.search("[஀-௿]", text) else "en"


ref = [l.split("\t") for l in pathlib.Path(sys.argv[1]).read_text().splitlines()]
ref = [(float(a), float(b), who, text) for a, b, who, text in ref]
out = sys.stdin.read()
heard = [
    (float(a), float(b), who, text)
    for a, b, who, text in re.findall(r"^ +([\d.]+)-([\d.]+) +\[.*?\] (.+?): (.*) \[.*?\]$", out, re.M)
]
for line in out.splitlines():
    if "real time" in line or "error" in line:
        print(line)

# Each heard passage belongs to the reference line it overlaps most.
matched = {i: [] for i in range(len(ref))}
for h in heard:
    best = max(range(len(ref)), key=lambda i: min(h[1], ref[i][1]) - max(h[0], ref[i][0]))
    matched[best].append(h)
wrong, total, kept, labels, right = {}, {}, 0, {}, 0
for i, (_, _, who, text) in enumerate(ref):
    got = " ".join(h[3] for h in matched[i])
    kind = script(text)
    a, b = words(text, kind != "en"), words(got, kind != "en")
    wrong[kind] = wrong.get(kind, 0) + errors(a, b)
    total[kind] = total.get(kind, 0) + len(a)
    kept += script(got) == kind
    speakers = {h[2] for h in matched[i]}
    if len(speakers) == 1:
        label = speakers.pop()
        right += labels.setdefault(who, label) == label and list(labels.values()).count(label) == 1
    if errors(a, b) > len(a) / 4 or script(got) != kind:
        print(f"  differs: {text}\n      got: {got}")
for kind in total:
    unit = "words" if kind == "en" else "characters"
    print(f"  {kind}: {wrong[kind]} of {total[kind]} {unit} wrong ({100 * wrong[kind] / total[kind]:.0f}%)")
print(f"  own script kept: {kept} of {len(ref)} lines; right speaker: {right} of {len(ref)} lines")
