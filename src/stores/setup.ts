import { create } from "zustand";

/** The guided first setup, in the order it is gone through. */
export const SETUP_STEPS = ["welcome", "permissions", "words", "assistant", "try", "done"] as const;
export type SetupStep = (typeof SETUP_STEPS)[number];

const KEY = "setup";
/** Gone through or skipped. Not the name of a step. */
const OVER = "over";
/** Never needed: this person used the app before the setup existed. */
const USED = "used";
/** Set once the reminder of what is still open was put away. Never cleared. */
const QUIET = "setup-reminder-hidden";

const isStep = (value: string | null): value is SetupStep => SETUP_STEPS.includes(value as SetupStep);

interface SetupState {
  /** False until it is known whether this person needs the setup. */
  known: boolean;
  /** The step that is showing, or null when the app itself is. */
  step: SetupStep | null;
  /** Remembered on this Mac, so that closing the app comes back to it. */
  show: (step: SetupStep) => void;
  /** Whether what is still open may be mentioned in the app: only after the setup, until that is put away. */
  reminds: boolean;
  /** Gone through or skipped. It is not offered again by itself. */
  finish: () => void;
  /** Never needed. Nothing is offered, and nothing is mentioned. */
  leaveAlone: () => void;
  /** Puts the reminder away for good. */
  hideReminder: () => void;
  /** It could not be found out. The app shows, and the next start asks again. */
  leaveOpen: () => void;
}

/** What was remembered when the app was last open. */
export function restored(): Pick<SetupState, "known" | "step" | "reminds"> {
  const saved = localStorage.getItem(KEY);
  const reminds = saved === OVER && localStorage.getItem(QUIET) === null;
  return { known: saved !== null, step: isStep(saved) ? saved : null, reminds };
}

export const useSetup = create<SetupState>((set) => ({
  ...restored(),
  show: (step) => {
    localStorage.setItem(KEY, step);
    set({ known: true, step });
  },
  finish: () => {
    localStorage.setItem(KEY, OVER);
    set({ known: true, step: null, reminds: localStorage.getItem(QUIET) === null });
  },
  leaveAlone: () => {
    localStorage.setItem(KEY, USED);
    set({ known: true, step: null, reminds: false });
  },
  hideReminder: () => {
    localStorage.setItem(QUIET, "yes");
    set({ reminds: false });
  },
  leaveOpen: () => set({ known: true, step: null }),
}));

export const stepAfter = (step: SetupStep): SetupStep | undefined => SETUP_STEPS[SETUP_STEPS.indexOf(step) + 1];
export const stepBefore = (step: SetupStep): SetupStep | undefined => SETUP_STEPS[SETUP_STEPS.indexOf(step) - 1];

/** From Settings: the same steps again, each showing how things stand now. */
export const openSetup = () => useSetup.getState().show("welcome");
