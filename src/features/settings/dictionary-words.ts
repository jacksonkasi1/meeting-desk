import type { DictionaryWord } from "@/types";

/** As Rust checks them again; see crates/types/src/dictionary.rs. */
export const MOST_WORDS = 500;
export const LONGEST_WORD = 80;
export const MOST_EXAMPLES = 30;

const plain = (text: string) => text.trim().replace(/\s+/g, " ");

/** Every way it was heard, each on its own. */
export function examplesOf(heard: string): string[] {
  const all = heard.split(/[,;\n]/).map((example) => plain(example.replace(/^[\s.!?"“”]+|[\s.!?"“”]+$/g, "")));
  const known = new Set<string>();
  return all.filter((example) => {
    const key = example.toLowerCase();
    return key !== "" && !known.has(key) && known.add(key);
  });
}

/** A name without examples stands for itself. */
const keysOf = ({ heard, write }: DictionaryWord) => {
  const examples = examplesOf(heard);
  return (examples.length ? examples : [write]).map((key) => key.toLowerCase());
};

export const tidied = (word: DictionaryWord): DictionaryWord => ({
  heard: examplesOf(word.heard).join(", "),
  write: plain(word.write),
});

/** Why this word cannot be saved beside the others, or null. */
export function problemOf(word: DictionaryWord, others: DictionaryWord[]): string | null {
  const { heard, write } = tidied(word);
  const hasLetters = (text: string) => /[\p{L}\p{N}]/u.test(text);
  const examples = examplesOf(heard);
  if (!hasLetters(write) || !examples.every(hasLetters) || (word.heard.trim() && !heard)) return "Use letters or digits.";
  if (examples.length > MOST_EXAMPLES) return `Use at most ${MOST_EXAMPLES} examples.`;
  const long = examples.find((example) => example.length > LONGEST_WORD);
  if (long) return "One example is too long. Put a comma between examples.";
  const taken = new Set(others.flatMap(keysOf));
  const twice = keysOf({ heard, write }).find((key) => taken.has(key));
  if (twice) return examples.length > 1 ? `“${twice}” is already in your dictionary.` : "This word is already in your dictionary.";
  return null;
}
