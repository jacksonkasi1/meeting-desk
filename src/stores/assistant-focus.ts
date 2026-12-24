import { create } from "zustand";
import type { AssistantFocus, AssistantSelection, MeetingPart } from "@/types";

/**
 * What a person is looking at in a meeting. Screens report it here, so that
 * the Assistant knows what "this" means without knowing the screens.
 */
interface FocusState {
  focus: AssistantFocus | null;
  title: string | null;
  look: (meetingId: string, title: string, part: MeetingPart) => void;
  /** Leaves the meeting, unless another one is already shown. */
  leave: (meetingId: string) => void;
  select: (selection: AssistantSelection | null) => void;
  setNotesBlock: (block: number | null) => void;
}

export const useAssistantFocus = create<FocusState>((set) => ({
  focus: null,
  title: null,
  look: (meetingId, title, part) =>
    set(({ focus }) => ({
      title,
      focus:
        focus?.meetingId === meetingId && focus.part === part
          ? focus
          : { meetingId, part, selection: null, notesBlock: null },
    })),
  leave: (meetingId) =>
    set(({ focus, title }) =>
      focus?.meetingId === meetingId ? { focus: null, title: null } : { focus, title },
    ),
  select: (selection) => set(({ focus }) => ({ focus: focus && { ...focus, selection } })),
  setNotesBlock: (notesBlock) => set(({ focus }) => ({ focus: focus && { ...focus, notesBlock } })),
}));
