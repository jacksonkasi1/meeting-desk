export interface Range {
  start: number;
  end: number;
}

/** Builds a case-insensitive matcher, or null when there is nothing to find. */
export function matcher(query: string): RegExp | null {
  const text = query.trim();
  if (!text) return null;
  // A regular expression keeps offsets exact where changing case would not.
  return new RegExp(text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu");
}

export function findRanges(text: string, pattern: RegExp | null): Range[] {
  if (!pattern) return [];
  return [...text.matchAll(pattern)].map((m) => ({ start: m.index, end: m.index + m[0].length }));
}
