import { applyNotesEdit, undoNotesEdit } from "@/stores/notes-edits";
import { attempt, notify } from "@/stores/toasts";
import type { AssistantFocus } from "@/types";

/** Puts an answer where a person is writing, or else at the end of the notes. */
export async function insertIntoNotes({ meetingId, part }: AssistantFocus, markdown: string): Promise<void> {
  const spot = { kind: part === "notes" ? "cursor" : "end" } as const;
  const undo = await attempt(() => applyNotesEdit(meetingId, { spot, markdown }));
  if (!undo) return;
  notify("Added to my thoughts", {
    label: "Undo",
    run: () => void attempt(() => undoNotesEdit(meetingId, undo)),
  });
}
