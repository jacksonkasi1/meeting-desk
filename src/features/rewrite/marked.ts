import type { TextIssue } from "@/types";

/** A piece of a text: plain, or the place of a mistake. */
export interface Piece {
  text: string;
  /** Which of the issues it is, counted as Rust counts them. */
  issue: number | null;
}

/** The text cut at its mistakes. Places are UTF-16 units, as in a string here. */
export function pieces(text: string, issues: TextIssue[]): Piece[] {
  const out: Piece[] = [];
  let at = 0;
  issues.forEach(({ from, length }, issue) => {
    // Out of place or over another: shown as plain text rather than wrongly.
    if (from < at || length <= 0 || from + length > text.length) return;
    if (from > at) out.push({ text: text.slice(at, from), issue: null });
    out.push({ text: text.slice(from, from + length), issue });
    at = from + length;
  });
  if (at < text.length) out.push({ text: text.slice(at), issue: null });
  return out;
}

/** "2 things to check", for a line under the text. */
export function countText(issues: TextIssue[]): string | null {
  if (issues.length === 0) return null;
  const spelling = issues.filter((issue) => issue.kind === "spelling").length;
  const grammar = issues.length - spelling;
  const say = (count: number, one: string, many: string) => (count === 1 ? `1 ${one}` : `${count} ${many}`);
  const parts = [
    spelling > 0 ? say(spelling, "spelling mistake", "spelling mistakes") : null,
    grammar > 0 ? say(grammar, "grammar mistake", "grammar mistakes") : null,
  ].filter((part) => part !== null);
  return `${parts.join(" and ")}. Click a marked word to fix it.`;
}
