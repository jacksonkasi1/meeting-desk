import { coalesce } from "@/lib/coalesce";
import { latestOnly } from "@/lib/latest";
import { api, on, toAppError } from "@/services/api";
import { covers, inView, isAnswering, scopeFor, useAssistant } from "@/stores/assistant-state";
import { useLibrary } from "@/stores/library";
import { attempt } from "@/stores/toasts";
import type { AssistantChange, AssistantFocus, AssistantWriting, Conversation } from "@/types";

const { getState: get, setState: set } = useAssistant;
const currentId = () => get().conversation?.info.id;

/** Another conversation was chosen meanwhile: what still arrives is not for this one. */
const shown = latestOnly();
let stillShown = shown();

function show(conversation: Conversation | null): void {
  const id = conversation?.info.id;
  // The words so far stay until the finished answer replaces them.
  const writing = id && isAnswering(conversation) ? get().writing : null;
  set({ conversation, writing: writing?.conversationId === id ? writing : null });
}

const reload = coalesce(async () => {
  const id = currentId();
  if (!id) return;
  const still = stillShown;
  try {
    const conversation = await api.getConversation(id);
    if (still()) show(conversation);
  } catch (cause) {
    if (still() && toAppError(cause).code === "not_found") newConversation();
  }
});

export const loadConversations = coalesce(async () => {
  const conversations = await attempt(api.listConversations);
  if (conversations) set({ conversations });
});

/** Starts afresh; what was typed stays. On the full page it is about all meetings, whatever was open before. */
export function newConversation(): void {
  stillShown = shown();
  set({ kept: null, conversation: null, writing: null, scope: null, quote: null, error: null, asking: false, history: false });
}

export async function openConversation(id: string): Promise<void> {
  stillShown = shown();
  const still = stillShown;
  const conversation = await attempt(() => api.getConversation(id));
  if (!conversation || !still()) return;
  set({ scope: conversation.info.scope, quote: null, error: null, asking: false, history: false });
  show(conversation);
}

/** What "this" means in a question, if the question may reach it. */
function focusOf(scope: ReturnType<typeof scopeFor>): AssistantFocus | null {
  const { quote } = get();
  const seen = inView()?.focus ?? null;
  if (quote) {
    const { meetingId, part, selection } = quote;
    const notesBlock = seen?.meetingId === meetingId && seen.part === part ? seen.notesBlock : null;
    return { meetingId, part, selection, notesBlock };
  }
  return seen && covers(scope, seen.meetingId) ? { ...seen, selection: null } : null;
}

/** Asks what was typed, or a suggestion. Words that cannot be asked are kept. */
export async function send(text = get().draft): Promise<void> {
  const { asking, conversation, scope: chosen } = get();
  if (!text.trim()) return;
  const keep = () => set((s) => ({ draft: s.draft || text }));
  if (asking || isAnswering(conversation)) return keep();
  const still = stillShown;
  const scope = scopeFor(chosen, inView());
  set({ asking: true, error: null });
  try {
    const next = await api.askAssistant({
      conversationId: conversation?.info.id ?? null,
      text: text.trim(),
      scope,
      focus: focusOf(scope),
    });
    if (!still()) return;
    set((s) => ({ asking: false, scope, quote: null, draft: s.draft === text ? "" : s.draft }));
    show(next);
    // It may have gone on before this answer arrived.
    void reload();
  } catch (cause) {
    if (!still()) return;
    keep();
    set({ asking: false, error: toAppError(cause) });
  }
}

export function stop(): void {
  const id = currentId();
  if (id) void attempt(() => api.stopAssistant(id));
}

export async function answerAgain(messageId: string): Promise<void> {
  const still = stillShown;
  const next = await attempt(() => api.retryAssistant(messageId));
  if (!next || !still()) return;
  set({ writing: null });
  show(next);
  void reload();
}

/** Shows what became of a proposed change without waiting for the event. */
export function replaceChange(messageId: string, change: AssistantChange): void {
  const { conversation } = get();
  if (!conversation) return;
  const messages = conversation.messages.map((message) =>
    message.id === messageId
      ? { ...message, changes: message.changes.map((c) => (c.id === change.id ? change : c)) }
      : message,
  );
  set({ conversation: { ...conversation, messages } });
}

export async function renameConversation(id: string, title: string): Promise<void> {
  await attempt(() => api.renameConversation(id, title));
  await Promise.all([loadConversations(), reload()]);
}

export async function deleteConversation(id: string): Promise<void> {
  const deleted = await attempt(async () => {
    await api.deleteConversation(id);
    return true;
  });
  if (deleted && currentId() === id) newConversation();
  await loadConversations();
}

function onWriting(writing: AssistantWriting): void {
  if (writing.conversationId === currentId() && isAnswering(get().conversation)) set({ writing });
}

/** Keeps the conversation current, also while it is not on the screen. */
export function followConversations(): () => void {
  const subscriptions = [
    on("assistant-writing", onWriting),
    on("assistant-changed", (id) => {
      if (id === currentId()) void reload();
      if (get().conversations) void loadConversations();
    }),
    on("meetings-changed", () => {
      if (useLibrary.getState().meetings) void useLibrary.getState().load();
    }),
  ];
  return () => subscriptions.forEach((unsubscribe) => unsubscribe());
}
