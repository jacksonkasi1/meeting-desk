import { useCallback, useEffect, useRef, useState } from "react";
import { api, toAppError } from "@/services/api";
import { notifyError } from "@/stores/toasts";
import type { Segment } from "@/types";

export interface Playback {
  playingId: string | null;
  toggle: (segment: Segment) => void;
}

/** The backend plays at most this much of a passage, with a short margin. */
const MAX_MS = 120_000;
const MARGIN_MS = 300;

/**
 * The backend does not report when playback ends, so the button returns to
 * Play after the length of the segment.
 */
export function usePlayback(): Playback {
  const [playingId, setPlayingId] = useState<string | null>(null);
  const playing = useRef<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  const mark = useCallback((id: string | null) => {
    clearTimeout(timer.current);
    playing.current = id;
    setPlayingId(id);
  }, []);

  const toggle = useCallback(
    (segment: Segment) => {
      const stopping = playing.current === segment.id;
      mark(stopping ? null : segment.id);
      const command = stopping ? api.stopPlayback() : api.playSegment(segment.id);
      command.then(
        () => {
          if (playing.current !== segment.id) return;
          const length = Math.min(MAX_MS, segment.endMs - segment.startMs) + MARGIN_MS;
          timer.current = setTimeout(() => mark(null), length);
        },
        (cause: unknown) => {
          // Another passage may be playing by now, and keeps its mark.
          if (playing.current === segment.id || stopping) mark(null);
          notifyError(toAppError(cause));
        },
      );
    },
    [mark],
  );

  useEffect(
    () => () => {
      clearTimeout(timer.current);
      if (playing.current) void api.stopPlayback().catch(() => undefined);
    },
    [],
  );
  return { playingId, toggle };
}
