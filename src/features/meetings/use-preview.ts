import { create } from "zustand";
import { useAssistant } from "@/stores/assistant";

const KEY = "preview-hidden";

interface PreviewState {
  /** Remembered on this Mac. */
  hidden: boolean;
  toggle: () => void;
}

/** Whether the panel beside the meetings is wanted. */
export const usePreview = create<PreviewState>((set, get) => ({
  hidden: localStorage.getItem(KEY) !== "false",
  toggle: () => {
    const hidden = !get().hidden;
    localStorage.setItem(KEY, String(hidden));
    set({ hidden });
  },
}));

/** It gives way to the Assistant, which takes the same place. */
export const useRoomForPreview = () => !useAssistant((s) => s.open);
