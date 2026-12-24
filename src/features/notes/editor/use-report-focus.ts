import type { Editor } from "@tiptap/react";
import { useEffect } from "react";
import { useAssistantFocus } from "@/stores/assistant-focus";
import { type TextKey, textOf } from "@/stores/texts";
import type { MeetingPart } from "@/types";
import { selectedWords } from "./selected";
import { blockAt } from "./text-blocks";

/** Two parts of a meeting can stand side by side: the one that is used is meant. */
function turnTo(meetingId: string, part: MeetingPart): boolean {
  const { focus, title, look } = useAssistantFocus.getState();
  if (focus?.meetingId !== meetingId) return false;
  if (focus.part !== part) look(meetingId, title ?? "", part);
  return true;
}

/** Tells the Assistant what is selected and where the cursor is. */
export function useReportFocus(editor: Editor, key: TextKey): void {
  useEffect(() => {
    const { meetingId, part } = textOf(key);
    // A quick note is not a part of a meeting.
    if (meetingId === null) return;
    const report = () => {
      if (!editor.isFocused || !turnTo(meetingId, part)) return;
      const { focus, select, setNotesBlock } = useAssistantFocus.getState();
      const { state } = editor;
      const block = part === "notes" ? blockAt(state.doc, state.selection.head) : null;
      if (block !== focus?.notesBlock) setNotesBlock(block);
      const text = selectedWords(state);
      if (text !== (focus?.selection?.text ?? null)) select(text ? { text, segmentIds: [] } : null);
    };
    // The passages beside it say themselves what they are.
    const onPress = ({ target }: Event) => {
      const passage = target instanceof Element && target.closest<HTMLElement>('[data-ask="transcript"]');
      if (passage) turnTo(meetingId, "transcript");
    };
    editor.on("selectionUpdate", report);
    editor.on("focus", report);
    document.addEventListener("pointerdown", onPress, true);
    return () => {
      editor.off("selectionUpdate", report);
      editor.off("focus", report);
      document.removeEventListener("pointerdown", onPress, true);
    };
  }, [editor, key]);
}
