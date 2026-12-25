import { create } from "zustand";

const KEY = "folders-folded";

interface FoldedState {
  /** The folders in the sidebar are folded away. Remembered on this Mac. */
  folded: boolean;
  toggle: () => void;
}

export const useFolded = create<FoldedState>((set, get) => ({
  folded: localStorage.getItem(KEY) === "true",
  toggle: () => {
    const folded = !get().folded;
    localStorage.setItem(KEY, String(folded));
    set({ folded });
  },
}));
