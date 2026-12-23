import type { LiveLine } from "@/types";

/**
 * Applies new and changed lines, matched by id and kept in id order. An empty
 * text means the model took its guess back, so that line goes.
 */
export function mergeLines(lines: LiveLine[], changes: LiveLine[]): LiveLine[] {
  if (changes.length === 0) return lines;
  const next = [...lines];
  for (const line of changes) {
    // Changes are almost always at the end, so search from there.
    const at = next.findLastIndex((l) => l.id <= line.id);
    const known = next[at]?.id === line.id;
    if (line.text === "") {
      if (known) next.splice(at, 1);
    } else if (known) next[at] = line;
    else next.splice(at + 1, 0, line);
  }
  return next;
}
