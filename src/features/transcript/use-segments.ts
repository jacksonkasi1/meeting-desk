import { useMemo, useState } from "react";
import type { Segment, Transcript } from "@/types";
import { groupStarts } from "./groups";
import { UNKNOWN } from "./speakers";

export interface SegmentFilter {
  visible: Segment[];
  /** The visible passages that carry their speaker's name. */
  starts: ReadonlySet<string>;
  flaggedCount: number;
  unknownCount: number;
  speakers: ReadonlySet<string>;
  flaggedOnly: boolean;
  toggleSpeaker: (id: string) => void;
  setFlaggedOnly: (on: boolean) => void;
  reset: () => void;
}

const NOBODY: ReadonlySet<string> = new Set();

export function useSegments({ segments, speakers }: Transcript): SegmentFilter {
  const [picked, setPicked] = useState(NOBODY);
  const [flaggedOnly, setFlaggedOnly] = useState(false);

  // A merged speaker no longer exists, so it must not hide everything.
  const active = useMemo(() => {
    const known = new Set([UNKNOWN, ...speakers.map((s) => s.id)]);
    return new Set([...picked].filter((id) => known.has(id)));
  }, [picked, speakers]);

  const visible = useMemo(
    () =>
      active.size === 0 && !flaggedOnly
        ? segments
        : segments.filter(
            (s) =>
              (active.size === 0 || active.has(s.speakerId ?? UNKNOWN)) &&
              (!flaggedOnly || s.review.length > 0),
          ),
    [segments, active, flaggedOnly],
  );
  const starts = useMemo(() => groupStarts(segments, visible), [segments, visible]);
  const flaggedCount = useMemo(() => segments.filter((s) => s.review.length > 0).length, [segments]);
  const unknownCount = useMemo(() => segments.filter((s) => !s.speakerId).length, [segments]);

  return {
    visible,
    starts,
    flaggedCount,
    unknownCount,
    speakers: active,
    flaggedOnly,
    toggleSpeaker: (id) => {
      const next = new Set(active);
      if (!next.delete(id)) next.add(id);
      setPicked(next);
    },
    setFlaggedOnly,
    reset: () => {
      setPicked(NOBODY);
      setFlaggedOnly(false);
    },
  };
}
