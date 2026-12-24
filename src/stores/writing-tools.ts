import { create } from "zustand";

const KEY = "writing-tools";
const FORMAT = "format";

interface WritingToolsState {
  /** The buttons for bold, lists and such show below every text. Remembered on this Mac. */
  format: boolean;
  toggleFormat: () => void;
}

export const useWritingTools = create<WritingToolsState>((set, get) => ({
  format: localStorage.getItem(KEY) === FORMAT,
  toggleFormat: () => {
    const format = !get().format;
    if (format) localStorage.setItem(KEY, FORMAT);
    else localStorage.removeItem(KEY);
    set({ format });
  },
}));
