import { create } from "zustand";

/** The guided first setup, in the order it is gone through. */
export const SETUP_STEPS = ["welcome", "permissions", "words", "assistant", "try", "done"] as const;
export type SetupStep = (typeof SETUP_STEPS)[number];

const KEY = "setup";
/** Not the name of a step. */
const OVER = "over";

const isStep = (value: string | null): value is SetupStep => SETUP_STEPS.includes(value as SetupStep);

interface SetupState {
  /** False until it is known whether this person needs the setup. */
  known: boolean;
  /** The step that is showing, or null when the app itself is. */
  step: SetupStep | null;
  /** Remembered on this Mac, so that closing the app comes back to it. */
  show: (step: SetupStep) => void;
  /** Over, or never needed. It is not offered again by itself. */
  finish: () => void;
  /** It could not be found out. The app shows, and the next start asks again. */
  leaveOpen: () => void;
}

/** What was remembered when the app was last open. */
export function restored(): Pick<SetupState, "known" | "step"> {
  const saved = localStorage.getItem(KEY);
  return { known: saved !== null, step: isStep(saved) ? saved : null };
}

export const useSetup = create<SetupState>((set) => ({
  ...restored(),
  show: (step) => {
    localStorage.setItem(KEY, step);
    set({ known: true, step });
  },
  finish: () => {
    localStorage.setItem(KEY, OVER);
    set({ known: true, step: null });
  },
  leaveOpen: () => set({ known: true, step: null }),
}));

export const stepAfter = (step: SetupStep): SetupStep | undefined => SETUP_STEPS[SETUP_STEPS.indexOf(step) + 1];
export const stepBefore = (step: SetupStep): SetupStep | undefined => SETUP_STEPS[SETUP_STEPS.indexOf(step) - 1];

/** From Settings: the same steps again, each showing how things stand now. */
export const openSetup = () => useSetup.getState().show("welcome");
