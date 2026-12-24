import { create } from "zustand";
import { api } from "@/services/api";
import { quickNotes } from "@/services/quick-notes";
import { revisions } from "@/stores/quick-revisions";
import { type TextKey, textOf, type WrittenPart } from "@/stores/texts";
import type { SummaryDocument } from "@/types";

/** Where a text comes from and goes to. Only `stores/notes.ts` uses these. */
interface TextSource {
  /** `id` is that of the meeting, or of the quick note. */
  load: (id: string) => Promise<unknown>;
  save: (id: string, doc: unknown) => Promise<unknown>;
}

/** What is known about an open summary besides its text. */
export type SummaryInfo = Omit<SummaryDocument, "doc" | "meetingId"> & {
  /** A newer one was written while a person changed this one. */
  replaced?: boolean;
};

export const useSummaryInfo = create<Record<string, SummaryInfo | undefined>>(() => ({}));

export const infoOf = (meetingId: string) => useSummaryInfo.getState()[meetingId];

export const keepInfo = ({ meetingId, revision, edited, versions }: SummaryDocument): void =>
  useSummaryInfo.setState({ [meetingId]: { revision, edited, versions } });

export const forgetInfo = (meetingId: string): void => useSummaryInfo.setState({ [meetingId]: undefined });

const UNKNOWN: SummaryInfo = { revision: -1, edited: false, versions: [] };

const SOURCES: Record<WrittenPart, TextSource> = {
  notes: {
    load: async (meetingId) => (await api.getNotesDocument(meetingId)).doc,
    save: (meetingId, doc) => api.saveNotesDocument(meetingId, doc),
  },
  summary: {
    load: async (meetingId) => {
      const summary = await api.getSummaryDocument(meetingId);
      keepInfo(summary);
      return summary.doc;
    },
    save: async (meetingId, doc) => {
      // Without knowing which one it was, the app keeps it as an earlier one.
      const info = infoOf(meetingId) ?? UNKNOWN;
      const { revision, replaced } = await api.saveSummaryDocument(meetingId, doc, info.revision);
      // What was replaced is not what is on the screen: that is fetched next.
      const next = replaced ? { replaced } : { revision, edited: true };
      useSummaryInfo.setState({ [meetingId]: { ...info, ...next } });
    },
  },
  quick: {
    load: async (id) => {
      const { doc, revision } = await quickNotes.get(id);
      revisions.set(id, revision);
      return doc;
    },
    save: async (id, doc) => {
      const { revision } = await quickNotes.save(id, doc, revisions.get(id) ?? 0);
      revisions.set(id, revision);
    },
  },
};

export function sourceOf(key: TextKey) {
  const { id, part } = textOf(key);
  return {
    load: () => SOURCES[part].load(id),
    save: (doc: unknown) => SOURCES[part].save(id, doc),
  };
}
