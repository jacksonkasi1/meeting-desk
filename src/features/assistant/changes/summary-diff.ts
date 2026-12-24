import type { ActionItem, SummaryContent } from "@/types";

export interface LineChange {
  before: string;
  after: string;
}

export interface SectionChange {
  title: string;
  /** Only what differs. */
  lines: LineChange[];
}

const toDo = ({ text, owner }: ActionItem) => (owner ? `${text} (${owner})` : text);

const wordsOf = (text: string) => new Set(text.toLowerCase().match(/[\p{L}\p{M}\p{N}]+/gu));

/** From 0 for no word in common to 1 for the same words. */
function likeness(a: string, b: string): number {
  const [one, other] = [wordsOf(a), wordsOf(b)];
  const shared = [...one].filter((word) => other.has(word)).length;
  return shared / Math.max(1, Math.max(one.size, other.size));
}

const ALIKE = 0.4;

/** Pairs each changed line with the one it was made from. The rest is added or removed. */
export function changedLines(before: string[], after: string[]): LineChange[] {
  const removed = before.filter((line) => !after.includes(line));
  const added = after.filter((line) => !before.includes(line));
  // The same number of lines: each was rewritten in its place, as in a translation.
  if (before.length === after.length && removed.length === added.length) {
    return removed.map((line, index) => ({ before: line, after: added[index] ?? "" }));
  }
  const left = [...removed];
  const pairs = added.map((line) => {
    const scores = left.map((other) => likeness(other, line));
    const best = scores.indexOf(Math.max(...scores));
    const match = (scores[best] ?? 0) >= ALIKE ? left.splice(best, 1)[0] : undefined;
    return { before: match ?? "", after: line };
  });
  return [...pairs, ...left.map((line) => ({ before: line, after: "" }))];
}

/** The parts of a summary that would change. */
export function summaryChanges(before: SummaryContent, after: SummaryContent): SectionChange[] {
  const overview = (content: SummaryContent) => [content.overview.trim()].filter(Boolean);
  return [
    { title: "Overview", lines: changedLines(overview(before), overview(after)) },
    { title: "Key points", lines: changedLines(before.keyPoints, after.keyPoints) },
    { title: "Decisions", lines: changedLines(before.decisions, after.decisions) },
    { title: "To-dos", lines: changedLines(before.actions.map(toDo), after.actions.map(toDo)) },
  ].filter(({ lines }) => lines.length > 0);
}
