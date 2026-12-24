import { create } from "zustand";
import { latestOnly } from "@/lib/latest";
import { api } from "@/services/api";
import type { Meeting } from "@/types";

interface LibraryState {
  /** Every meeting, newest first. Null until something needs them. */
  meetings: Meeting[] | null;
  load: () => Promise<void>;
}

const request = latestOnly();
const EVERYTHING = { text: null, statuses: [], fromMs: null, toMs: null, folderId: null };

/** All meetings by name, for choosing and naming them outside the list of meetings. */
export const useLibrary = create<LibraryState>((set) => ({
  meetings: null,
  load: async () => {
    const newest = request();
    // Without them the Assistant still works; names appear on the next change.
    const items = await api.listMeetings(EVERYTHING).catch(() => null);
    if (items && newest()) set({ meetings: items.map(({ meeting }) => meeting) });
  },
}));
