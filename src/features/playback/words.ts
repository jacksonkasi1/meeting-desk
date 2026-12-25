import type { Range } from "@/lib/find";

/**
 * Where the words of a passage are. Whole words in any script: Tamil letters
 * that belong together are never cut apart.
 */
export function wordsOf(text: string, language?: string | null): Range[] {
  const words: Range[] = [];
  let segmenter: Intl.Segmenter;
  try {
    segmenter = new Intl.Segmenter(language ?? undefined, { granularity: "word" });
  } catch {
    // A language the system does not know is cut as any other.
    segmenter = new Intl.Segmenter(undefined, { granularity: "word" });
  }
  for (const { index, segment, isWordLike } of segmenter.segment(text)) {
    if (isWordLike) words.push({ start: index, end: index + segment.length });
  }
  return words;
}

/** What a person can hear a word take: its letters, as they are read. */
const lengthOf = (text: string, { start, end }: Range) => [...text.slice(start, end)].length;

export interface HeardWord {
  /** Its place among the words, or -1 before the first and without any. */
  index: number;
  /** When the next word begins, counted from the start of the meeting. */
  nextMs: number | null;
}

/**
 * The word that is probably being said at a time. An estimate: the passage
 * knows only when it starts and ends, so each word gets a share of that time
 * as long as the word is.
 */
export function heardWord(text: string, words: Range[], startMs: number, endMs: number, atMs: number): HeardWord {
  if (words.length === 0 || endMs <= startMs) return { index: -1, nextMs: null };
  if (atMs < startMs) return { index: -1, nextMs: startMs };
  const lengths = words.map((word) => lengthOf(text, word));
  const total = lengths.reduce((sum, length) => sum + length, 0);
  const span = endMs - startMs;
  let before = 0;
  for (let index = 0; index < words.length; index++) {
    before += lengths[index] ?? 0;
    const untilMs = startMs + (span * before) / total;
    if (atMs < untilMs) return { index, nextMs: index + 1 < words.length ? untilMs : null };
  }
  // After its end the last word stays, until another passage is heard.
  return { index: words.length - 1, nextMs: null };
}
