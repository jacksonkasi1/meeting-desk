import { create } from "zustand";
import { useAssistantFocus } from "@/stores/assistant-focus";
import { useLibrary } from "@/stores/library";
import { useNav } from "@/stores/nav";
import type {
  AppError,
  AssistantFocus,
  AssistantScope,
  AssistantSelection,
  AssistantWriting,
  Conversation,
  ConversationInfo,
  MeetingPart,
} from "@/types";

/** What was selected, to ask about. */
export interface Quote {
  meetingId: string;
  part: MeetingPart;
  selection: AssistantSelection;
  /** It goes when the selection goes, until a person turns to the Assistant. */
  loose: boolean;
}

/** The meeting a person is looking at. */
export interface Look {
  focus: AssistantFocus;
  title: string;
}

interface AssistantState {
  /** The panel beside a page. */
  open: boolean;
  /** The panel shows earlier conversations instead of this one. */
  history: boolean;
  /** The full screen shows them beside it. */
  column: boolean;
  /** Null until something is asked. */
  conversation: Conversation | null;
  /** The answer that is being written. */
  writing: AssistantWriting | null;
  draft: string;
  quote: Quote | null;
  /** Null follows the meeting in view. */
  scope: AssistantScope | null;
  asking: boolean;
  error: AppError | null;
  conversations: ConversationInfo[] | null;
  /** The meeting that was in view when the Assistant took the whole page. */
  kept: Look | null;
  /** Goes up each time the field should take the keyboard. */
  wantsKeyboard: number;
}

export const useAssistant = create<AssistantState>(() => ({
  open: false,
  history: false,
  column: true,
  conversation: null,
  writing: null,
  draft: "",
  quote: null,
  scope: null,
  asking: false,
  error: null,
  conversations: null,
  kept: null,
  wantsKeyboard: 0,
}));

const isFull = () => useNav.getState().route.name === "assistant";
export const isShown = () => useAssistant.getState().open || isFull();

const look = (focus: AssistantFocus | null, title: string | null): Look | null =>
  focus && { focus, title: title ?? "" };

export function inView(): Look | null {
  const { focus, title } = useAssistantFocus.getState();
  return look(focus, title) ?? (isFull() ? useAssistant.getState().kept : null);
}

export function useInView(): Look | null {
  const focus = useAssistantFocus((s) => s.focus);
  const title = useAssistantFocus((s) => s.title);
  const kept = useAssistant((s) => s.kept);
  const full = useNav((s) => s.route.name === "assistant");
  return look(focus, title) ?? (full ? kept : null);
}

/** The meetings a question reaches: as chosen, or the one in view, or all. */
export const scopeFor = (chosen: AssistantScope | null, seen: Look | null): AssistantScope =>
  chosen ?? (seen ? { kind: "meetings", ids: [seen.focus.meetingId] } : { kind: "all" });

export function covers(scope: AssistantScope, meetingId: string): boolean {
  if (scope.kind === "all") return true;
  if (scope.kind === "meetings") return scope.ids.includes(meetingId);
  const meeting = useLibrary.getState().meetings?.find(({ id }) => id === meetingId);
  return meeting?.folderId === scope.id;
}

/** An answer is on its way. */
export function isAnswering(conversation: Conversation | null): boolean {
  const kind = conversation?.messages.at(-1)?.state.kind;
  return kind === "waiting" || kind === "reading" || kind === "writing";
}
