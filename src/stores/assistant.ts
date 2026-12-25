import { covers, inView, isShown, scopeFor, useAssistant } from "@/stores/assistant-state";
import { followConversations, loadConversations, newConversation, send } from "@/stores/assistant-talk";
import { useAssistantFocus } from "@/stores/assistant-focus";
import { useLibrary } from "@/stores/library";
import { go, goBack, useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import type { AssistantFocus, AssistantSelection } from "@/types";

export { useAssistant } from "@/stores/assistant-state";

const { getState: get, setState: set } = useAssistant;

/** What had the keyboard before the panel opened. */
let cameFrom: HTMLElement | null = null;

const takeKeyboard = () => set((s) => ({ wantsKeyboard: s.wantsKeyboard + 1 }));

/** What the Assistant shows besides the conversation. */
function loadLists(): void {
  void useLibrary.getState().load();
  void loadConversations();
}

/** Opens the panel beside the page, or leaves it as it is, and goes to its field. */
export function openAssistant(): void {
  if (!isShown()) {
    cameFrom = document.activeElement as HTMLElement | null;
    set({ open: true, history: false });
    loadLists();
    takeSelection(useAssistantFocus.getState().focus);
  }
  takeKeyboard();
}

/** Opens it to ask about these meetings, in a conversation of their own. */
export function openAssistantWith(ids: string[]): void {
  newConversation();
  openAssistant();
  set({ scope: { kind: "meetings", ids }, quote: null });
}

export function closeAssistant(): void {
  if (useNav.getState().route.name === "assistant") goBack();
  set({ open: false, kept: null });
  if (cameFrom?.isConnected) cameFrom.focus();
  cameFrom = null;
}

/** The whole page for the conversation. A meeting it was opened beside stays in view. */
export function expandAssistant(): void {
  const { open, quote } = get();
  if (useNav.getState().route.name !== "assistant") {
    set({ kept: open ? inView() : null, quote: quote && { ...quote, loose: false }, history: false });
    go({ name: "assistant" });
    loadLists();
  }
  takeKeyboard();
}

/** Back beside the page it was opened from. */
export function collapseAssistant(): void {
  set({ open: true, history: false });
  goBack();
  takeKeyboard();
}

export function toggleAssistant(): void {
  if (useNav.getState().route.name === "assistant") collapseAssistant();
  else if (get().open) closeAssistant();
  else openAssistant();
}

interface Ask {
  text: string;
  /** Asks at once instead of leaving the words to be finished. */
  send?: boolean;
}

/**
 * Opens the Assistant with a selection to ask about. The meeting is the one in
 * view unless it is given.
 */
export function askAbout(selection: AssistantSelection, meetingId?: string, ask?: Ask): void {
  const focus = useAssistantFocus.getState().focus;
  const id = meetingId ?? focus?.meetingId;
  if (!id || !selection.text.trim()) return;
  // A conversation about other meetings does not quietly get this one too.
  if (!covers(scopeFor(get().scope, inView()), id)) newConversation();
  openAssistant();
  const part = focus?.meetingId === id ? focus.part : "notes";
  set({ quote: { meetingId: id, part, selection, loose: false }, history: false });
  if (ask?.send) void send(ask.text);
  else if (ask) set((s) => ({ draft: s.draft || ask.text }));
}

/** Asks about the meeting in view. The place that shows the conversation is already open. */
export function askInPlace(text: string): void {
  const question = text.trim();
  if (!question) return;
  const seen = inView();
  if (seen && !covers(scopeFor(get().scope, seen), seen.focus.meetingId)) newConversation();
  set({ history: false });
  void send(question);
}

/** Opens the Assistant for the meeting in view and sends the question. */
export function askAssistant(text: string): void {
  if (!text.trim()) return;
  const seen = inView();
  if (seen && !covers(scopeFor(get().scope, seen), seen.focus.meetingId)) newConversation();
  openAssistant();
  askInPlace(text);
}

/** Text selected beside the open Assistant is what "this" means. */
function takeSelection(focus: AssistantFocus | null): void {
  const selection = focus?.selection;
  if (!focus || !selection?.text.trim() || !isShown()) return;
  const { meetingId, part } = focus;
  if (!covers(scopeFor(get().scope, inView()), meetingId)) return;
  set({ quote: { meetingId, part, selection, loose: true } });
}

/** A person turned to the Assistant: what they selected stays, whatever the page does. */
export function holdQuote(): void {
  const { quote } = get();
  if (quote?.loose) set({ quote: { ...quote, loose: false } });
}

/** With a new recording, questions are about it and not about the meeting before. */
function turnToRecording(id: string | undefined): void {
  if (id && get().conversation && !covers(scopeFor(get().scope, inView()), id)) newConversation();
}

/** Connects the Assistant to the app. Returns a cleanup function. */
export function followAssistant(): () => void {
  const conversations = followConversations();
  const selection = useAssistantFocus.subscribe(({ focus }, before) => {
    if (focus?.selection === before.focus?.selection) return;
    if (focus?.selection) takeSelection(focus);
    else if (get().quote?.loose) set({ quote: null });
  });
  const recording = useRecording.subscribe(({ status }, before) => {
    if (status?.meetingId !== before.status?.meetingId) turnToRecording(status?.meetingId);
  });
  return () => {
    conversations();
    selection();
    recording();
  };
}
