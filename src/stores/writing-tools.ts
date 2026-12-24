import { create } from "zustand";

const KEY = "writing-tools";

/** The bar below a text that is open. */
export type WritingBar = "format" | "transform";

interface WritingToolsState {
  bar: WritingBar | null;
  /** Remembered on this Mac, for every text. */
  toggle: (bar: WritingBar) => void;
}

const kept = localStorage.getItem(KEY);

export const useWritingTools = create<WritingToolsState>((set, get) => ({
  bar: kept === "format" || kept === "transform" ? kept : null,
  toggle: (bar) => {
    const next = get().bar === bar ? null : bar;
    if (next) localStorage.setItem(KEY, next);
    else localStorage.removeItem(KEY);
    set({ bar: next });
  },
}));
