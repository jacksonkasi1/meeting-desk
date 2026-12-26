import type { RewriteCard, RewriteRequest, RewriteText, TextIssue } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import { fail } from "./fail";
import type { State } from "./state";

const SELECTED = "Plese send the report to the hole team.";

/** Where a whole word stands, or -1. */
const place = (text: string, word: string) => text.search(new RegExp(`\\b${word}\\b`));

/** As macOS would find them in the text above. */
const issuesOf = (text: string, skipped: string[]): TextIssue[] =>
  (
    [
      ["Plese", ["Please", "Pleas"], "spelling", null],
      ["hole", ["whole"], "grammar", "This word may be the wrong one here."],
    ] as const
  )
    .filter(([word]) => place(text, word) >= 0 && !skipped.includes(word))
    .map(([word, suggestions, kind, note]) => ({
      kind,
      from: place(text, word),
      length: word.length,
      suggestions: [...suggestions],
      note,
    }));

const NEW: Record<RewriteRequest["action"], (request: RewriteRequest) => string> = {
  fix_grammar: () => "Please send the report to the whole team.",
  rephrase: () => "Could you share the report with the whole team?",
  shorter: () => "Please send everyone the report.",
  translate: ({ language }) => `(${language}) Please send the report to the whole team.`,
  own: ({ instruction }) => `(${instruction}) Please send the report to the whole team.`,
};

/** What the card of a selected text holds; the page never has to send it back. */
export const rewriteCard = {
  id: 1,
  selected: SELECTED as string | null,
  text: SELECTED,
  skipped: [] as string[],
  inserted: null as string | null,
  copied: null as string | null,
  /** What Insert answers: the app of the test takes the text, or does not. */
  insertAs: "replaced" as "replaced" | "copied" | "kept",
};

export function resetRewrite(): void {
  Object.assign(rewriteCard, {
    id: 1,
    selected: SELECTED,
    text: SELECTED,
    skipped: [],
    inserted: null,
    copied: null,
    insertAs: "replaced",
  });
}

const shown = (): RewriteText => ({
  text: rewriteCard.text,
  issues: issuesOf(rewriteCard.text, rewriteCard.skipped),
  changed: rewriteCard.text !== rewriteCard.selected,
});

const mine = (id: unknown) => {
  if (id !== rewriteCard.id) fail("invalid_state", "This text is no longer selected.", "Select it and try again.");
};

function card(state: State): RewriteCard {
  const { online, writingMemory, appearance } = state.settings;
  const local = state.models.find((model) => model.descriptor.purpose === "summary" && model.active);
  const base = { id: rewriteCard.id, remembers: writingMemory.on, appearance, help: null, trouble: null };
  if (rewriteCard.selected === null) {
    const trouble = { code: "invalid_state" as const, message: "No text is selected.", action: "Select some text, then try again." };
    return { ...base, text: null, trouble, model: null, noModel: null };
  }
  if (online.assistant && online.rewrites) {
    return { ...base, text: shown(), model: { kind: "online", name: online.assistant.name }, noModel: null };
  }
  if (local) return { ...base, text: shown(), model: { kind: "local", name: local.descriptor.name }, noModel: null };
  const noModel = { code: "model_missing" as const, message: "No model writes new versions yet.", action: "Choose a model for summaries under AI Models." };
  return { ...base, text: shown(), model: null, noModel };
}

export const rewriteCommands: Commands = {
  rewrite_card: (state) => card(state),
  rewrite_run: (_, { id, request }: { id?: number; request?: RewriteRequest }) => {
    mine(id);
    if (request) rewriteCard.text = NEW[request.action](request);
    return shown();
  },
  rewrite_reset: (_, { id }) => {
    mine(id);
    rewriteCard.text = rewriteCard.selected ?? "";
    return shown();
  },
  rewrite_answer: (state, { id, issue, answer }) => {
    mine(id);
    const found = issuesOf(rewriteCard.text, rewriteCard.skipped)[issue];
    if (!found) fail("invalid_state", "This mistake is gone.");
    const word = rewriteCard.text.slice(found.from, found.from + found.length);
    if (answer.kind === "fix") {
      const { text } = rewriteCard;
      rewriteCard.text = text.slice(0, found.from) + found.suggestions[answer.suggestion] + text.slice(found.from + found.length);
    } else {
      rewriteCard.skipped.push(word);
      if (answer.kind === "know") {
        const { typingCheck } = state.settings;
        state.settings = { ...state.settings, typingCheck: { ...typingCheck, words: [...typingCheck.words, word] } };
        bus.emit("settings-changed");
      }
    }
    return shown();
  },
  rewrite_insert: (_, { id }) => {
    mine(id);
    if (rewriteCard.insertAs === "replaced") rewriteCard.inserted = rewriteCard.text;
    if (rewriteCard.insertAs === "copied") rewriteCard.copied = rewriteCard.text;
    return rewriteCard.insertAs;
  },
  rewrite_copy: (_, { id }) => {
    mine(id);
    rewriteCard.copied = rewriteCard.text;
    return null;
  },
  rewrite_close: () => null,
  open_rewrite: () => null,
  set_online_rewrites: (state, { on }) => {
    const { online } = state.settings;
    state.settings = { ...state.settings, online: { ...online, rewrites: on === true && online.assistant !== null } };
    bus.emit("settings-changed");
    return state.settings;
  },
};
