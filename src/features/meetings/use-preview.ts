import { create } from "zustand";
import { useAssistant } from "@/stores/assistant";
import { useCalendar } from "@/stores/calendar";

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
    // There is room for one of the two beside the list.
    if (!hidden) useCalendar.getState().setOpen(false);
  },
}));

useCalendar.subscribe(({ open }) => {
  if (open && !usePreview.getState().hidden) usePreview.getState().toggle();
});

/** It gives way to the Assistant, which takes the same place. */
export const useRoomForPreview = () => !useAssistant((s) => s.open);
