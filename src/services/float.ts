import { call } from "@/services/api";
import { listenHere } from "@/services/listen";
import type {
  AccessibilityState,
  DictationHelp,
  DictationStatus,
  DictationWords,
  FloatAction,
  FloatForm,
  FloatPoint,
  FloatStatus,
  LearnAnswer,
  Shortcut,
  ShortcutInfo,
} from "@/types";

/** What the floating control's own page may ask for. */
export const float = {
  ready: () => call<FloatStatus>("float_ready"),
  /** The shrinking animation is over, so the window can shrink too. */
  settled: (form: FloatForm) => call<null>("float_settled", { form }),
  /** Height of what is drawn, in CSS pixels. Rust limits it. */
  height: (height: number) => call<null>("float_height", { height }),
  press: (action: FloatAction) => call<null>("float_press", { action }),
  menu: (action: FloatAction | null) => call<null>("float_menu", { action }),
  /** The pointer moved 4 px while pressed. Rust follows it from here. */
  drag: () => call<null>("float_drag"),
  /** Whether a corrected word goes into the dictionary. */
  learn: (answer: LearnAnswer) => call<null>("float_learn", { answer }),
  answerCall: (id: number, yes: boolean) => call<null>("answer_call_notice", { id, yes }),
};

/** Also for the microphone in our own text fields. */
export const dictation = {
  /** Starts for the field that has the cursor in this window, or finishes. */
  here: () => call<null>("dictate_here"),
  /** Whether a text of this window has the cursor. Then the shortcut writes there too. */
  field: (has: boolean) => call<null>("dictation_field", { has }),
  /** What a person made of words dictated into this window. True if a word is offered for the dictionary. */
  corrected: (before: string, after: string) => call<boolean>("dictation_corrected", { before, after }),
  /** Throws away what was said. */
  cancel: () => call<null>("dictation_cancel"),
  /** Esc: nothing is typed, but what was said is shown and kept. */
  escape: () => call<null>("dictation_escape"),
  keep: () => call<null>("dictation_keep"),
  dismiss: () => call<null>("dictation_dismiss"),
  copy: () => call<null>("dictation_copy"),
  paste: () => call<null>("dictation_paste"),
  help: (help: DictationHelp) => call<null>("dictation_help", { help }),
};

export const shortcuts = {
  list: () => call<ShortcutInfo[]>("shortcuts"),
  set: (action: FloatAction, shortcut: Shortcut | null) =>
    call<ShortcutInfo>("set_shortcut", { action, shortcut }),
  /** While a new one is being pressed. */
  pause: (paused: boolean) => call<null>("pause_shortcuts", { paused }),
  accessibility: () => call<AccessibilityState>("accessibility"),
  requestAccessibility: () => call<null>("request_accessibility"),
};

interface FloatEvents {
  "float-status": FloatStatus;
  /** Null once the pointer has left. */
  "float-pointer": FloatPoint | null;
  /** To the window that called `dictation.here`, or whose field had the cursor. */
  "dictation-status": DictationStatus;
  "dictation-words": DictationWords;
  /** 0 to 1, about 20 a second. */
  "dictation-level": number;
  /** The text for the field that had the cursor. */
  "dictation-insert": string;
  "shortcuts-changed": null;
  /** A middle or side button, while a new shortcut is being chosen. */
  "mouse-pressed": number;
}

export const onFloat = <K extends keyof FloatEvents>(
  event: K,
  handler: (payload: FloatEvents[K]) => void,
): (() => void) => listenHere(event, handler);
