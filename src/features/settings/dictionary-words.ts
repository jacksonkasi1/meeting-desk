import type { DictionaryWord } from "@/types";

/** As Rust checks them again; see crates/types/src/dictionary.rs. */
export const MOST_WORDS = 500;
export const LONGEST_WORD = 80;

const plain = (text: string) => text.trim().replace(/\s+/g, " ");
/** A name without anything heard stands for itself. */
const keyOf = ({ heard, write }: DictionaryWord) => (heard || write).toLowerCase();

export const tidied = (word: DictionaryWord): DictionaryWord => ({
  heard: plain(word.heard),
  write: plain(word.write),
});

/** Why this word cannot be saved beside the others, or null. */
export function problemOf(word: DictionaryWord, others: DictionaryWord[]): string | null {
  const { heard, write } = tidied(word);
  const hasLetters = (text: string) => /[\p{L}\p{N}]/u.test(text);
  if (!hasLetters(write) || (heard && !hasLetters(heard))) return "Use letters or digits.";
  if (others.some((other) => keyOf(other) === keyOf({ heard, write }))) return "This word is already in your dictionary.";
  return null;
}
