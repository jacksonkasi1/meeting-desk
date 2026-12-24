import { create } from "zustand";

interface BriefState {
  brief: { id: number; message: string } | null;
}

/** Long enough to see that it worked. */
export const BRIEF_MS = 1500;
let nextId = 1;
let timer: ReturnType<typeof setTimeout>;

export const useBrief = create<BriefState>(() => ({ brief: null }));

/** Says in a word or two that something worked which cannot be seen, such as "Copied". */
export function notifyDone(message: string): void {
  clearTimeout(timer);
  useBrief.setState({ brief: { id: nextId++, message } });
  timer = setTimeout(() => useBrief.setState({ brief: null }), BRIEF_MS);
}
