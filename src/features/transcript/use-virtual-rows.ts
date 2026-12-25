import {
  defaultRangeExtractor,
  measureElement,
  type Range as VisibleRange,
  useVirtualizer,
} from "@tanstack/react-virtual";
import { type Ref, useCallback, useImperativeHandle, useRef } from "react";
import type { Away } from "@/features/playback/follow";
import type { Segment } from "@/types";
import { useFollowHeard } from "./use-follow-heard";

/** Typical heights, until a row is measured. */
const WITH_NAME = 84;
const WITHOUT_NAME = 44;
/** Frames to wait for a row far away to be rendered before focusing it. */
const FOCUS_FRAMES = 20;

export interface SegmentListHandle {
  reveal: (index: number, align?: "start" | "center") => void;
  /** Scrolls to the row, makes it active and gives it keyboard focus. */
  focus: (index: number) => void;
  /** Goes back to the passage being heard, and stays with it. */
  follow: () => void;
}

interface VirtualRowsOptions {
  ref: Ref<SegmentListHandle>;
  segments: Segment[];
  starts: ReadonlySet<string>;
  activeId: string | null;
  onActive: (id: string) => void;
  /** The passage being heard. The list keeps it in sight until a person scrolls away. */
  heardId: string | null;
  onAway: (away: Away) => void;
}

/** Renders only the rows near the view, so an all-day meeting stays quick. */
export function useVirtualRows(options: VirtualRowsOptions) {
  const { ref, segments, starts, activeId, onActive, heardId, onAway } = options;
  const scroller = useRef<HTMLDivElement>(null);
  const activeIndex = Math.max(0, segments.findIndex((s) => s.id === activeId));

  // The active row stays mounted when scrolled away, keeping focus and drafts.
  const rangeExtractor = useCallback(
    (range: VisibleRange) => {
      const rows = defaultRangeExtractor(range);
      if (activeIndex < range.count && !rows.includes(activeIndex)) rows.push(activeIndex);
      return rows.sort((a, b) => a - b);
    },
    [activeIndex],
  );

  // This project does not use the React Compiler, which the rule is about.
  // eslint-disable-next-line react-hooks/incompatible-library
  const virtualizer = useVirtualizer({
    count: segments.length,
    getScrollElement: () => scroller.current,
    estimateSize: (index) => (starts.has(segments[index]?.id ?? "") ? WITH_NAME : WITHOUT_NAME),
    getItemKey: (index) => segments[index]?.id ?? index,
    overscan: 8,
    // Rows have no height while the summary is showing; what was known counts.
    measureElement: (row, entry, instance) =>
      measureElement(row, entry, instance) ||
      (instance.measurementsCache[instance.indexFromElement(row)]?.size ?? WITHOUT_NAME),
    rangeExtractor,
  });

  const focus = (index: number) => {
    const segment = segments[index];
    if (!segment) return;
    onActive(segment.id);
    virtualizer.scrollToIndex(index, { align: "auto" });
    let frames = 0;
    const attempt = () => {
      const row = scroller.current?.querySelector<HTMLElement>(`[data-index="${index}"]`);
      if (row) row.focus({ preventScroll: true });
      else if (frames++ < FOCUS_FRAMES) requestAnimationFrame(attempt);
    };
    requestAnimationFrame(attempt);
  };

  const heardIndex = heardId ? segments.findIndex((s) => s.id === heardId) : -1;
  const follow = useFollowHeard({ scroller, virtualizer, heardIndex, onAway });

  useImperativeHandle(ref, () => ({
    focus,
    follow,
    reveal: (index, align = "center") => virtualizer.scrollToIndex(index, { align }),
  }));

  return { scroller, virtualizer, activeIndex, focus };
}
