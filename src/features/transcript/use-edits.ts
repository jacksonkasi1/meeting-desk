import { useMemo } from "react";
import { api } from "@/services/api";
import { copyText } from "@/services/clipboard";
import { notifyDone } from "@/stores/brief";
import { attempt } from "@/stores/toasts";
import type { Segment, Transcript } from "@/types";
import { offerWord, textBefore } from "./use-learn";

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
      text: async (id, text) => {
        const before = await textBefore(meetingId, id);
        if (await apply(() => api.editSegment(id, text))) void offerWord(before, text);
      },
      speaker: async (id, speakerId) => void (await apply(() => api.reassignSegment(id, speakerId))),
      flag: async ({ id, review }) =>
        void (await apply(() => api.setSegmentFlag(id, review.length === 0))),
      undo: async () => {
        if (await apply(() => api.undoEdit(meetingId))) notifyDone("Undone");
      },
      copy: (text) => copyText(text),
    };
  }, [meetingId, set]);
}
