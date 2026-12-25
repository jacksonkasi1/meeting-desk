import { create } from "zustand";
import { closeAssistant, useAssistant } from "@/stores/assistant";
import { useNav } from "@/stores/nav";

const KEY = "calendar-open";

interface CalendarState {
  /** Wanted beside the meetings. Remembered on this Mac. */
  open: boolean;
  /** The day whose meetings it lists, by its noon. Today again after the app starts. */
  day: number;
  setOpen: (open: boolean) => void;
  setDay: (day: number) => void;
}

const noonOf = (at: number) => new Date(at).setHours(12, 0, 0, 0);

/** The days beside the list of meetings. */
export const useCalendar = create<CalendarState>((set) => ({
  open: localStorage.getItem(KEY) === "true",
  setOpen: (open) => {
    localStorage.setItem(KEY, String(open));
    set({ open });
  },
  day: noonOf(Date.now()),
  setDay: (day) => set({ day: noonOf(day) }),
}));

/** It belongs to the list of meetings, and gives way to the Assistant, which takes the same place. */
export const calendarShowing = (): boolean =>
  useCalendar.getState().open && useNav.getState().route.name === "meetings" && !useAssistant.getState().open;

export function useCalendarShowing(): boolean {
  const open = useCalendar((s) => s.open);
  const here = useNav((s) => s.route.name === "meetings");
  const room = !useAssistant((s) => s.open);
  return open && here && room;
}

/** Shows or hides it. Asking for it sends the Assistant away. */
export function toggleCalendar(): void {
  const showing = calendarShowing();
  if (!showing && useAssistant.getState().open) closeAssistant();
  useCalendar.getState().setOpen(!showing);
}
