import type { AssistantAsk, AssistantMessage, Conversation, MessageState, ProposedChange } from "@/types";
import { ANSWER, change, EVERY_CHANGE, message, SOURCES, talk } from "./assistant";
import type { Commands } from "./backend";
import { bus } from "./bus";
import { setSummary, summaryCommands, summaryOf } from "./commands-summary";
import { fail, found } from "./fail";
import type { State } from "./state";

/** Slow enough to watch in a browser, quick in tests. */
const TESTING = import.meta.env.MODE === "test";
const PACE_MS = TESTING ? 1 : 45;
const WORDS_AT_ONCE = TESTING ? 12 : 1;
const timers = new Set<ReturnType<typeof setTimeout>>();
let count = 0;

export function haltAssistant(): void {
  timers.forEach(clearTimeout);
  timers.clear();
}
const later = (steps: number, run: () => void) => {
  const timer = setTimeout(() => {
    timers.delete(timer);
    run();
  }, steps * PACE_MS);
  timers.add(timer);
};

const conversationOf = (state: State, id: string) =>
  found(state.assistant.conversations.find((c) => c.info.id === id));
const withMessage = (state: State, id: string) =>
  found(state.assistant.conversations.find((c) => c.messages.some((m) => m.id === id)));
const messageOf = (state: State, id: string): AssistantMessage =>
  found(withMessage(state, id).messages.find((m) => m.id === id));
const changeOf = (state: State, messageId: string, changeId: string) =>
  found(messageOf(state, messageId).changes.find((c) => c.id === changeId));
const changed = ({ info }: Conversation) => bus.emit("assistant-changed", info.id);

/** The kind of change a request is about. */
const WANTED: [RegExp, string][] = [
  [/title|organi|project/i, "library"],
  [/speaker/i, "speaker"],
  [/note/i, "notes"],
  [/summary|wording|grammar|translate|shorter/i, "summary"],
  [/delete/i, "deleteMeeting"],
  [/open the/i, "open"],
];

/** Other words for what is selected in the notes. */
function aboutSelection({ messages }: Conversation): (() => ProposedChange) | undefined {
  const asked = messages.findLast((m) => m.role === "person");
  const before = asked?.selection?.text;
  if (!before || !/^(polish|rewrite|shorten)/i.test(asked.text)) return undefined;
  return () => ({ kind: "notes", meetingId: "m-review", meetingTitle: "Vendor onboarding review", spot: { kind: "selection" }, before, markdown: `Kindly: ${before}` });
}

function answer(conversation: Conversation, empty: AssistantMessage): void {
  const question = conversation.messages.findLast((m) => m.role === "person")?.text ?? "";
  const kind = WANTED.find(([words]) => words.test(question))?.[1];
  const make = kind ? EVERY_CHANGE[kind] : aboutSelection(conversation);
  const text = make ? "This is what I would change." : ANSWER;
  const going = () => ["waiting", "reading", "writing"].includes(empty.state.kind);
  const move = (next: MessageState) => {
    empty.state = next;
    changed(conversation);
  };
  const words = text.match(/\S+\s*/g) ?? [];
  const write = (upTo: number) => {
    if (!going()) return;
    if (empty.text.length >= text.length) {
      Object.assign(empty, { text, ...(make ? { changes: [change(`x-${count++}`, make())] } : { sources: SOURCES }) });
      move({ kind: "done" });
      return;
    }
    empty.text = words.slice(0, upTo).join("");
    bus.emit("assistant-writing", { conversationId: conversation.info.id, messageId: empty.id, text: empty.text });
    later(1, () => write(upTo + WORDS_AT_ONCE));
  };
  later(8, () => going() && move({ kind: "reading" }));
  later(30, () => {
    if (!going()) return;
    move({ kind: "writing" });
    write(1);
  });
}

function ask(state: State, { conversationId, text, scope, focus }: AssistantAsk): Conversation {
  const all = state.assistant.conversations;
  const conversation = conversationId ? conversationOf(state, conversationId) : talk(`c-new-${count++}`, text, 0, []);
  if (!conversationId) all.unshift(conversation);
  Object.assign(conversation.info, { scope, updatedAtMs: Date.now() });
  const empty = message(`a-new-${count++}`, "assistant", "", { state: { kind: "waiting" } });
  conversation.messages.push(message(`q-new-${count++}`, "person", text, { selection: focus?.selection ?? null }), empty);
  answer(conversation, empty);
  return conversation;
}

/** Makes a change and returns how to undo it, or nothing if it cannot be. */
function perform(state: State, what: ProposedChange, skip: number[]): (() => void) | undefined {
  const { meetings, folders } = structuredClone({ meetings: state.meetings, folders: state.folders });
  const back = () => {
    Object.assign(state, { meetings, folders });
    bus.emit("meetings-changed");
  };
  if (what.kind === "library") {
    const changes = what.plan.changes.filter((_, index) => !skip.includes(index));
    summaryCommands.apply_library_plan?.(state, { plan: { changes } });
    return back;
  }
  if (what.kind === "summary") {
    const { summary } = summaryOf(state, what.meetingId);
    if (summary) setSummary(state, what.meetingId, { summary: { ...summary, ...what.after } });
    return () => setSummary(state, what.meetingId, { summary });
  }
  if (what.kind === "createFolder") state.folders.push({ id: `f-${what.name}`, name: what.name, icon: "folder", color: "gray" });
  if (what.kind === "renameFolder") found(state.folders.find((f) => f.id === what.folderId)).name = what.newName;
  if (what.kind === "deleteFolder") state.folders = state.folders.filter((f) => f.id !== what.folderId);
  bus.emit("meetings-changed");
  return what.kind === "summarise" || what.kind === "transcribeAgain" ? undefined : back;
}

function settle(state: State, messageId: string, changeId: string, next: "applied" | "rejected" | "undone", canUndo = false) {
  const it = changeOf(state, messageId, changeId);
  Object.assign(it, { state: next, canUndo });
  changed(withMessage(state, messageId));
  return it;
}

export const assistantCommands: Commands = {
  list_conversations: (state) => state.assistant.conversations.map((c) => c.info),
  get_conversation: (state, { id }) => conversationOf(state, id),
  ask_assistant: (state, args) => ask(state, args.ask),
  retry_assistant: (state, { messageId }) => {
    const conversation = withMessage(state, messageId);
    const empty = messageOf(state, messageId);
    Object.assign(empty, { text: "", sources: [], changes: [], state: { kind: "waiting" } });
    answer(conversation, empty);
    return conversation;
  },
  stop_assistant: (state, { conversationId }) => {
    const conversation = conversationOf(state, conversationId);
    Object.assign(conversation.messages.at(-1) ?? {}, { state: { kind: "stopped" } });
    changed(conversation);
    return null;
  },
  rename_conversation: (state, { id, title }) => {
    const conversation = conversationOf(state, id);
    conversation.info.title = title;
    changed(conversation);
    return null;
  },
  delete_conversation: (state, { id }) => {
    const all = state.assistant.conversations;
    all.splice(all.indexOf(conversationOf(state, id)), 1);
    return null;
  },
  apply_assistant_change: (state, { messageId, changeId, skip }) => {
    const { what } = changeOf(state, messageId, changeId);
    if (["notes", "open", "deleteMeeting"].includes(what.kind)) fail("invalid_input", "The window does this itself.");
    const undo = perform(state, what, skip);
    if (undo) state.assistant.undo.set(changeId, undo);
    return settle(state, messageId, changeId, "applied", !!undo);
  },
  undo_assistant_change: (state, { messageId, changeId }) => {
    found(state.assistant.undo.get(changeId))();
    return settle(state, messageId, changeId, "undone");
  },
  reject_assistant_change: (state, { messageId, changeId }) => settle(state, messageId, changeId, "rejected"),
  settle_assistant_change: (state, { messageId, changeId, state: next, notes }) => {
    if (notes) state.assistant.notesUndo.set(changeId, notes);
    return settle(state, messageId, changeId, next, !!notes);
  },
  notes_change_undo: (state, { changeId }) => found(state.assistant.notesUndo.get(changeId)),
};
