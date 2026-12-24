import { create } from "zustand";

const KEY = "backlog-hidden";

interface BacklogState {
  /** The offer to summarise older meetings is only in Settings. Remembered on this Mac. */
  hidden: boolean;
  hide: () => void;
}

export const useHiddenBacklog = create<BacklogState>((set) => ({
  hidden: localStorage.getItem(KEY) !== null,
  hide: () => {
    localStorage.setItem(KEY, "yes");
    set({ hidden: true });
  },
}));
