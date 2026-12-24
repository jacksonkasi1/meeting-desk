import { useEffect, useState } from "react";
import { on } from "@/services/api";
import { quickNotes } from "@/services/quick-notes";
import type { Meeting, QuickNoteInfo } from "@/types";

const CALM_MS = 300;

/** The quick notes that were added to a meeting. */
export function useAttachedNotes(meetingId: string): QuickNoteInfo[] {
  const [known, setKnown] = useState<{ meetingId: string; notes: QuickNoteInfo[] }>();
  useEffect(() => {
    let current = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    // Without them the meeting is whole all the same.
    const load = () =>
      void quickNotes.of(meetingId).then(
        (notes) => current && setKnown({ meetingId, notes }),
        () => undefined,
      );
    load();
    // Writing in a quick note tells of every save.
    const stop = on("quick-notes-changed", () => {
      clearTimeout(timer);
      timer = setTimeout(load, CALM_MS);
    });
    return () => {
      current = false;
      clearTimeout(timer);
      stop();
    };
  }, [meetingId]);
  return known?.meetingId === meetingId ? known.notes : NONE;
}

const NONE: QuickNoteInfo[] = [];

/** How many there are in all of these meetings, for a question about them. */
export function useAttachedCount(meetings: Pick<Meeting, "id">[]): number {
  const [count, setCount] = useState(0);
  const ids = meetings.map(({ id }) => id).join();
  useEffect(() => {
    let current = true;
    void quickNotes.list(null).then(
      (notes) => {
        const wanted = new Set(ids.split(","));
        if (current) setCount(notes.filter(({ meetingId }) => meetingId && wanted.has(meetingId)).length);
      },
      () => undefined,
    );
    return () => {
      current = false;
    };
  }, [ids]);
  return count;
}
