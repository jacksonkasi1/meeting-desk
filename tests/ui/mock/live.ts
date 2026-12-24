import type { LiveLine, LiveSpeaker, LiveTranscript } from "@/types";
import { bus } from "./bus";

const SENTENCES = [
  "Good morning, everyone. Let's start with the audit findings from last month.",
  "Two of the five are closed. The other three need an owner before Friday.",
  "அணுகல் அனுமதிகளை மறுஆய்வு செய்யும் பணி பாதி முடிந்துவிட்டது. மீதியை அடுத்த வாரத்திற்குள் முடித்துவிடுவோம்.",
  "Can we get that in writing for the board pack? They will ask about it, and it is easier to answer with a date and a name next to each finding.",
  "ठीक है, मैं आज शाम तक सभी तारीखों के साथ एक सारांश भेज दूँगा।",
  "Thank you. Next is the branch opening in March.",
];

const SPEAKERS: (LiveSpeaker | null)[] = [
  { kind: "you" },
  { kind: "you" },
  { kind: "voice", number: 1 },
  { kind: "voice", number: 1 },
  { kind: "voice", number: 2 },
  { kind: "others" },
  null,
];

const sentence = (id: number) => SENTENCES[id % SENTENCES.length] as string;
const speakerFor = (id: number): LiveSpeaker | null => SPEAKERS[id % SPEAKERS.length] ?? null;
const START_MS = 1500;
const WORD_MS = 300;

/** What had been said before the app was opened. */
export const saidBefore = (count: number, elapsedMs: number): LiveLine[] =>
  Array.from({ length: count }, (_, id) => ({
    id,
    startMs: Math.round((elapsedMs * id) / count),
    text: sentence(id),
    settled: true,
    speaker: speakerFor(id),
  }));

/** Sends the change, and keeps the whole, as the backend does. */
export function update(live: LiveTranscript, change: Partial<LiveTranscript>): void {
  const { lines = [], ...rest } = change;
  Object.assign(live, rest);
  for (const line of lines) {
    const at = live.lines.findIndex((l) => l.id === line.id);
    if (line.text === "") live.lines.splice(at, 1);
    else if (at === -1) live.lines.push(line);
    else live.lines[at] = line;
  }
  bus.emit("live-transcript", { ...live, lines });
}

/** Adds a word to the unsettled last line, or settles it and starts another. */
export function hear(live: LiveTranscript, elapsedMs: number): void {
  if (live.state === "off" || elapsedMs % WORD_MS !== 0) return;
  if (live.state === "starting") {
    if (elapsedMs >= START_MS && elapsedMs < 60_000) update(live, { state: "on" });
    return;
  }
  const last = live.lines.at(-1);
  if (!last || last.settled) {
    const id = last ? last.id + 1 : 0;
    const text = sentence(id).split(" ")[0] ?? "";
    update(live, {
      lines: [{ id, startMs: elapsedMs, text, settled: false, speaker: speakerFor(id) }],
    });
    return;
  }
  const words = sentence(last.id).split(" ");
  const heard = last.text.split(" ").length + 1;
  const text = words.slice(0, heard).join(" ");
  update(live, { lines: [{ ...last, text, settled: heard >= words.length }] });
}
