import { dictation } from "@/services/float";

/** How often it looks, and for how long. */
const EVERY_MS = 250;
const LONGEST_MS = 120_000;
/** Looks without a change after which a correction is finished: two seconds. */
const CALM = 8;

/** Ends the look at the words before. */
let finish: (() => void) | null = null;

const firstWords = (text: string, count: number) => text.trim().split(/\s+/).slice(0, count).join(" ");

/**
 * Notices that a person corrects a word right after it was dictated into a
 * text of this window, as Rust does in other apps. `read` gives what stands
 * there now, or null once the text is gone. Rust decides whether it is a word
 * to learn, and offers it.
 */
export function watchCorrection(typed: string, read: () => string | null, release?: () => void): void {
  finish?.();
  // What they correct from, which is their own text after the first time.
  let before = typed.trim();
  let count = before.split(/\s+/).length;
  if (!before) return release?.();
  let [last, asked, calm, looks] = [firstWords(before, count), firstWords(before, count), 0, 0];
  const ask = async () => {
    if (last === asked) return;
    const now = last;
    asked = now;
    // Not worth telling anybody about.
    if (await dictation.corrected(before, now).catch(() => false)) [before, count] = [now, now.split(/\s+/).length];
  };
  const stop = () => {
    clearInterval(timer);
    if (finish === end) finish = null;
    release?.();
    release = undefined;
  };
  const end = () => {
    void ask();
    stop();
  };
  const timer = setInterval(() => {
    const now = read();
    if (now === null || ++looks > LONGEST_MS / EVERY_MS) return end();
    // Sent: what comes next is another text.
    if (!now.trim() && count > 1) return end();
    // They may go on writing behind it.
    const text = firstWords(now, count);
    if (text && text !== last) [last, calm] = [text, 0];
    else if (++calm === CALM) void ask();
  }, EVERY_MS);
  finish = end;
}
