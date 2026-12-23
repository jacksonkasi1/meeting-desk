import { useEffect, useState } from "react";
import { mergeLines } from "@/lib/live-lines";
import { api, on } from "@/services/api";
import type { LiveLine, LiveTranscript } from "@/types";

/**
 * The words recognised so far, null when there are none to show, undefined
 * until that is known. Held only while the component is mounted; the backend
 * keeps the rest and gives it back on the next mount.
 */
export function useLiveTranscript(meetingId: string): LiveTranscript | null | undefined {
  const [state, setState] = useState<{ id: string; live: LiveTranscript | null }>();

  useEffect(() => {
    let live: LiveTranscript | null = null;
    // Updates that arrive while the full transcript loads are applied to it,
    // so that a line removed meanwhile does not come back.
    let early: LiveLine[] | null = [];
    let mounted = true;
    const show = (next: LiveTranscript | null) => {
      live = next;
      setState({ id: meetingId, live });
    };
    const unsubscribe = on("live-transcript", (update) => {
      if (update.meetingId !== meetingId) return;
      early?.push(...update.lines);
      show({ ...update, lines: mergeLines(live?.lines ?? [], update.lines) });
    });
    api.liveTranscript(meetingId).then(
      (full) => {
        if (!mounted) return;
        show(full ? { ...full, ...live, lines: mergeLines(full.lines, early ?? []) } : live);
        early = null;
      },
      () => {
        // The preview is optional; the recording itself is not affected.
        if (mounted) show(live);
        early = null;
      },
    );
    return () => {
      mounted = false;
      unsubscribe();
    };
  }, [meetingId]);

  return state?.id === meetingId ? state.live : undefined;
}
