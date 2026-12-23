import type { Segment } from "@/types";

/**
 * The passages that need a speaker's name above them. A run also breaks where
 * a filter hides what was said between. Unidentified passages never join, as they
 * may be by different people.
 */
export function groupStarts(all: Segment[], visible: Segment[]): ReadonlySet<string> {
  const shown = new Set(visible);
  const starts = new Set<string>();
  all.forEach((segment, index) => {
    if (!shown.has(segment)) return;
    const before = all[index - 1];
    const continues =
      before && shown.has(before) && segment.speakerId && before.speakerId === segment.speakerId;
    if (!continues) starts.add(segment.id);
  });
  return starts;
}
