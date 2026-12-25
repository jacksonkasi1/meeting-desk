import type { DictionaryWord, VoiceShortcut } from "@/types";
import { examplesOf } from "./dictionary-words";

/** As Rust checks them again; see crates/types/src/voice_shortcut.rs. */
export const MOST_SHORTCUTS = 200;
export const LONGEST_PHRASE = 60;
export const LONGEST_TEXT = 4000;

/** The words as they are compared: signs and capitals differ from one time to the next. */
const wordsOf = (phrase: string): string[] =>
  phrase
    .split(/\s+/)
    .map((word) => word.replace(/^[!-/:-@[-`{-~“”‘’…।]+|[!-/:-@[-`{-~“”‘’…।]+$/g, "").toLowerCase().replaceAll("’", "'"))
    .filter(Boolean);
const same = (a: string, b: string) => wordsOf(a).join(" ") === wordsOf(b).join(" ");

export const tidied = ({ say, write }: VoiceShortcut): VoiceShortcut => ({
  say: say.trim().replace(/\s+/g, " "),
  write: write.trim(),
});

/** Why this one cannot be saved, or null. */
export function problemOf({ say }: VoiceShortcut, others: VoiceShortcut[], dictionary: DictionaryWord[]): string | null {
  if ((say.match(/[\p{L}\p{N}]/gu) ?? []).length < 2) return "Use at least two letters for what you say.";
  if (others.some((other) => same(other.say, say))) return "You already say these words for another voice shortcut.";
  if (dictionary.some(({ heard }) => examplesOf(heard).some((example) => same(example, say)))) return "These words are already in your dictionary.";
  return null;
}

/** How it is used, once there is something to go by. */
export function hintOf(say: string): string {
  const words = wordsOf(say);
  const phrase = say.trim().replace(/[.,!?]+$/, "");
  if (words.length === 0) return "Pick words you wouldn't say otherwise, such as “my office address”.";
  if (words.length === 1) return `Say “insert ${phrase}”.`;
  if (words.length === 2 && ["my", "the", "our"].includes(words[0] ?? "")) {
    return `“${phrase}” is replaced in normal sentences too. Clearer words, such as “my office address”, avoid that.`;
  }
  return "Just say it while you talk.";
}
