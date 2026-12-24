import { api } from "@/services/api";
import { useSettings } from "@/stores/settings";
import { attempt, notify } from "@/stores/toasts";
import type { DictionaryWord, Transcript } from "@/types";

/** Pairs that were offered since the window opened. Nobody is asked twice. */
const offered = new Set<string>();

const learns = () => useSettings.getState().settings?.learnWords ?? false;
const textOf = ({ segments }: Transcript, id: string) => segments.find((segment) => segment.id === id)?.text;

/** The passage before it is changed. Null if nobody wants to know. */
export async function textBefore(meetingId: string, id: string): Promise<string | null> {
  if (!learns()) return null;
  return api.getTranscript(meetingId).then((transcript) => textOf(transcript, id) ?? null, () => null);
}

const add = (word: DictionaryWord) =>
  attempt(async () => {
    const { settings, update } = useSettings.getState();
    if (settings) await update({ dictionary: [word, ...settings.dictionary] });
  });

/** Offers a name for the dictionary once it was corrected by hand. */
export async function offerWord(before: string | null, after: string): Promise<void> {
  if (before === null || before === after) return;
  // Not worth telling anybody about.
  const word = await api.correctedWord(before, after).catch(() => null);
  if (!word) return;
  const pair = `${word.heard}\n${word.write}`.toLowerCase();
  if (offered.has(pair)) return;
  offered.add(pair);
  notify(`Always write “${word.write}”?`, { label: "Add", run: () => void add(word) });
}
