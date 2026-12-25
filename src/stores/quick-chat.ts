import { create } from "zustand";
import { closeAssistant, openAssistant, useAssistant } from "@/stores/assistant";
import type { Conversation } from "@/types";

interface QuickChatState {
  /** The conversation stands above the field. */
  open: boolean;
  /** The newest answer a person has had in front of them. */
  seen: string | null;
  /** Goes up each time the field should take the keyboard. */
  wantsKeyboard: number;
}

/** The small conversation above the question field of the Notetaker. */
export const useQuickChat = create<QuickChatState>(() => ({ open: false, seen: null, wantsKeyboard: 0 }));

const { setState: set } = useQuickChat;

export const showQuickChat = () => set({ open: true });
/** The conversation and what is typed stay. */
export const hideQuickChat = () => set({ open: false });

/** The same conversation on the whole of the window. */
export const expandQuickChat = () => openAssistant();

/** Back from the whole window, to where it was asked. */
export function returnToQuickChat(): void {
  closeAssistant();
  set((s) => ({ open: true, wantsKeyboard: s.wantsKeyboard + 1 }));
}

/** The answer that has ended, well or badly, if it is the newest message. */
export function finishedAnswer(conversation: Conversation | null): string | null {
  const last = conversation?.messages.at(-1);
  const ended = last?.role === "assistant" && (last.state.kind === "done" || last.state.kind === "failed");
  return ended ? last.id : null;
}

/** An answer arrived that nobody has looked at yet. */
export function useUnseenAnswer(): boolean {
  const finished = useAssistant((s) => finishedAnswer(s.conversation));
  const seen = useQuickChat((s) => s.seen);
  const open = useQuickChat((s) => s.open);
  return !open && finished !== null && finished !== seen;
}

export const markSeen = (answerId: string) => set({ seen: answerId });
