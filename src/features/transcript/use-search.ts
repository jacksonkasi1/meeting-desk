import { useDeferredValue, useMemo, useState } from "react";
import { findRanges, matcher, type Range } from "@/lib/find";
import type { Segment } from "@/types";

export interface Match {
  /** Position in the visible segments. */
  index: number;
  segmentId: string;
  /** Which match this is within its segment. */
  nth: number;
}

export interface TranscriptSearch {
  open: boolean;
  query: string;
  ranges: ReadonlyMap<string, Range[]>;
  count: number;
  /** Position of `match` among all matches. */
  position: number;
  match: Match | null;
  show: () => void;
  close: () => void;
  setQuery: (query: string) => void;
  step: (by: 1 | -1) => void;
}

export function useSearch(segments: Segment[]): TranscriptSearch {
  const [open, setOpen] = useState(false);
  const [query, setText] = useState("");
  const [cursor, setCursor] = useState(0);
  // Typing stays responsive while thousands of segments are searched.
  const settled = useDeferredValue(open ? query : "");

  const { ranges, matches } = useMemo(() => {
    const pattern = matcher(settled);
    const found = new Map<string, Range[]>();
    const all: Match[] = [];
    if (pattern) {
      segments.forEach((segment, index) => {
        const inSegment = findRanges(segment.text, pattern);
        if (inSegment.length === 0) return;
        found.set(segment.id, inSegment);
        inSegment.forEach((_, nth) => all.push({ index, segmentId: segment.id, nth }));
      });
    }
    return { ranges: found, matches: all };
  }, [segments, settled]);

  const count = matches.length;
  const position = count === 0 ? 0 : ((cursor % count) + count) % count;
  return {
    open,
    query,
    ranges,
    count,
    position,
    match: matches[position] ?? null,
    show: () => setOpen(true),
    close: () => {
      setOpen(false);
      setText("");
      setCursor(0);
    },
    setQuery: (next) => {
      setText(next);
      setCursor(0);
    },
    step: (by) => setCursor(position + by),
  };
}
