import { dictation } from "@/services/float";

/** How often it looks, and for how long. */
const EVERY_MS = 250;
const LONGEST_MS = 120_000;
/** Looks without a change after which a correction is finished: a second and a half. */
const CALM = 6;
/** One word can become a few. What they go on writing behind it is not looked at. */
const MORE_WORDS = 3;

/** Ends the look at the words before. */
let finish: (() => void) | null = null;

const firstWords = (text: string, count: number) => text.trim().split(/\s+/).slice(0, count).join(" ");

/**
 * Notices that a person corrects words right after they were dictated into a
 * text of this window, as Rust does in other apps. `read` gives what stands
 * there now, or null once the text is gone. Rust decides which words are worth
 * learning, and offers each of them once. It always gets the words as they were
 * dictated, so a word that is corrected twice is offered as it ends up.
 */
export function watchCorrection(typed: string, read: () => string | null, release?: () => void): void {
  finish?.();
  const before = typed.trim();
  const count = before.split(/\s+/).length;
  if (!before) return release?.();
  let [last, asked, calm, looks] = [before, before, 0, 0];
  const ask = () => {
    if (last === asked) return;
    asked = last;
    // Not worth telling anybody about.
    void dictation.corrected(before, last).catch(() => false);
  };
  const stop = () => {
    clearInterval(timer);
    if (finish === end) finish = null;
    release?.();
    release = undefined;
  };
  const end = () => {
    ask();
    stop();
  };
  const timer = setInterval(() => {
    const now = read();
    if (now === null || ++looks > LONGEST_MS / EVERY_MS) return end();
    // Sent: what comes next is another text.
    if (!now.trim() && count > 1) return end();
    const text = firstWords(now, count + MORE_WORDS);
    if (text && text !== last) [last, calm] = [text, 0];
    else if (++calm === CALM) ask();
  }, EVERY_MS);
  finish = end;
}
