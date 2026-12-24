/** Written without spaces between words. */
const NO_SPACES = /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Thai}]/u;
/** Nothing comes between these and what follows. */
const OPENS = /[\s([{<«“‘"'/@#-]$/u;
/** Belongs to the word before. */
const CLOSES = /^[\s.,;:!?…)\]}>»”’%/]/u;

const apart = (left: string, right: string): boolean => {
  if (!left || !right || OPENS.test(left) || CLOSES.test(right)) return false;
  const [before, after] = [[...left].at(-1) ?? "", [...right][0] ?? ""];
  return !(NO_SPACES.test(before) && NO_SPACES.test(after));
};

/** Dictated words with the spaces they need between what is before and after them. */
export function spaced(before: string, text: string, after: string): string {
  const words = text.trim();
  if (!words) return "";
  return `${apart(before, words) ? " " : ""}${words}${apart(words, after) ? " " : ""}`;
}
