import { useMemo } from "react";
import { api } from "@/services/api";
import { attempt, notify } from "@/stores/toasts";
import type { Segment, Transcript } from "@/types";

export interface Edits {
  text: (id: string, text: string) => Promise<void>;
  speaker: (id: string, speakerId: string | null) => Promise<void>;
  /** Flags a passage, or marks a flagged one as checked. */
  flag: (segment: Segment) => Promise<void>;
  undo: () => Promise<void>;
  copy: (text: string) => Promise<void>;
}

/** Each edit returns the whole updated transcript, which replaces ours. */
export function useEdits(meetingId: string, set: (transcript: Transcript) => void): Edits {
  return useMemo(() => {
    const apply = async (edit: () => Promise<Transcript>) => {
      const updated = await attempt(edit);
      if (updated) set(updated);
      return updated !== undefined;
    };
    return {
      text: async (id, text) => void (await apply(() => api.editSegment(id, text))),
      speaker: async (id, speakerId) => void (await apply(() => api.reassignSegment(id, speakerId))),
      flag: async ({ id, review }) =>
        void (await apply(() => api.setSegmentFlag(id, review.length === 0))),
      undo: async () => {
        if (await apply(() => api.undoEdit(meetingId))) notify("Change undone");
      },
      copy: async (text) => {
        const copied = await attempt(async () => {
          await navigator.clipboard.writeText(text);
          return true;
        });
        if (copied) notify("Text copied");
      },
    };
  }, [meetingId, set]);
}
