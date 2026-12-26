import type { DictationStatus, FloatForm, FloatStatus, Shortcut, ShortcutInfo } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import type { State } from "./state";

const WORDS = "I'll send the revised budget to the team before Friday, and we should ask Priya about the vendor contract.".split(" ");
const STEP_MS = 60;
const DONE_MS = 900;
let timers: ReturnType<typeof setTimeout>[] = [];
let ids = 0;

/** Ends a dictation of a state that is being replaced. */
export function haltDictation(): void {
  timers.forEach(clearTimeout);
  timers = [];
}
const after = (ms: number, run: () => void) => timers.push(setTimeout(run, ms));

export const makeFloatStatus = (): FloatStatus => ({
  form: "rest",
  place: "bottom",
  dictation: { phase: "idle" },
  recording: null,
  call: null,
  rewrites: false,
  voice: null,
  learn: null,
  shortcuts: [
    { action: "dictate", label: "⌥", problem: null },
    { action: "notetaker", label: "⌥M", problem: null },
    { action: "quick_notes", label: "⌥Q", problem: null },
  ],
});

/** Tells whoever asked: the floating control, or a text of the window. */
function tell(state: State, dictation: DictationStatus): void {
  state.dictation = dictation;
  if (!state.dictatingFloat) return bus.emit("dictation-status", dictation);
  const form: FloatForm = dictation.phase === "idle" ? "rest" : dictation.phase === "card" ? "card" : "live";
  state.float = { ...state.float, form, dictation };
  bus.emit("float-status", state.float);
}

const said = (count: number) => WORDS.slice(0, count).join(" ");

function start(state: State): void {
  const id = ++ids;
  tell(state, { phase: "starting", id });
  after(STEP_MS, () => tell(state, { phase: "listening", id, held: false, waitingForModel: false }));
  WORDS.forEach((_, i) =>
    after(STEP_MS * (i + 4), () => {
      state.said = said(i + 1);
      bus.emit("dictation-level", 0.3 + 0.6 * Math.abs(Math.sin(i * 1.7)));
      bus.emit("dictation-words", { id, settled: said(Math.max(0, i - 2)), partial: WORDS.slice(Math.max(0, i - 2), i + 1).join(" ") });
    }),
  );
}

function finish(state: State, id: number): void {
  haltDictation();
  tell(state, { phase: "finishing", id });
  after(STEP_MS, () => {
    if (!state.dictatingFloat && state.said) bus.emit("dictation-insert", state.said);
    tell(state, { phase: "done", id });
    after(DONE_MS, () => tell(state, { phase: "idle" }));
  });
}

function press(state: State, float: boolean): null {
  const { dictation } = state;
  if (dictation.phase === "starting" || dictation.phase === "listening") finish(state, dictation.id);
  else {
    haltDictation();
    Object.assign(state, { said: "", dictatingFloat: float });
    start(state);
  }
  return null;
}

const info = (action: ShortcutInfo["action"], shortcut: Shortcut | null, allowed: boolean): ShortcutInfo => {
  if (shortcut?.kind === "modifier") {
    return allowed ? { action, label: "⌥", problem: null } : { action, label: "⌥D", problem: "needs_accessibility" };
  }
  const label = { dictate: "⌥D", notetaker: "⌥M", quick_notes: "⌥Q", paste_last: "⌥V", rewrite: null, improve: "⌥R" }[action];
  // Only the ones that come with the app; the page names the others itself.
  const known = shortcut?.kind === "keys" && shortcut.code === { dictate: 2, notetaker: 46, quick_notes: 12, paste_last: 9, rewrite: -1, improve: 15 }[action];
  return { action, label: known ? label : null, problem: null };
};

const FIELD = { dictate: "dictate", notetaker: "notetaker", quick_notes: "quickNotes", paste_last: "pasteLast", rewrite: "rewrite", improve: "improve" } as const;

export const floatingCommands: Commands = {
  float_ready: (state) => state.float,
  float_settled: () => null,
  float_height: () => null,
  float_menu: () => null,
  float_drag: () => null,
  float_learn: () => null,
  float_press: (state, { action }) => (action === "dictate" ? press(state, true) : null),
  dictate_here: (state) => press(state, false),
  dictation_field: () => null,
  dictation_cancel: (state) => {
    haltDictation();
    tell(state, { phase: "idle" });
    return null;
  },
  dictation_escape: (state) => {
    haltDictation();
    const id = "id" in state.dictation ? state.dictation.id : 0;
    tell(state, state.said ? { phase: "card", id, text: state.said, copied: false, why: "escaped" } : { phase: "idle" });
    return null;
  },
  dictation_dismiss: (state) => {
    tell(state, { phase: "idle" });
    return null;
  },
  dictation_keep: () => null,
  dictation_copy: () => null,
  dictation_paste: () => null,
  dictation_help: () => null,
  shortcuts: ({ settings: { floating }, accessibility }) =>
    (["dictate", "notetaker", "quick_notes", "paste_last", "rewrite", "improve"] as const).map((action) => info(action, floating[FIELD[action]], accessibility.allowed)),
  set_shortcut: (state, { action, shortcut }: { action?: ShortcutInfo["action"]; shortcut?: Shortcut | null }) => {
    const name = action ?? "dictate";
    state.settings.floating = { ...state.settings.floating, [FIELD[name]]: shortcut ?? null };
    bus.emit("settings-changed");
    return info(name, shortcut ?? null, state.accessibility.allowed);
  },
  pause_shortcuts: () => null,
  keep_notetaker_on_top: (state, { on }: { on?: boolean }) => {
    state.settings.floating = { ...state.settings.floating, notetakerOnTop: on === true };
    bus.emit("settings-changed");
    return null;
  },
  // There is only this window, so it may always write.
  claim_notes: () => null,
  release_notes: (_, { key }) => {
    bus.emit("notes-released", key);
    return null;
  },
  open_main: () => null,
  close_window: () => null,
  accessibility: (state) => state.accessibility,
  request_accessibility: (state) => {
    state.accessibility = { allowed: true, wasAllowed: true };
    return null;
  },
};
