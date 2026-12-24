import { api, toAppError } from "@/services/api";
import { applyNotesEdit, undoNotesEdit } from "@/stores/notes-edits";
import { useAssistant } from "@/stores/assistant";
import type { AssistantChange } from "@/types";

/** The words the question was about, so that a later selection is not replaced instead. */
function askedAbout(messageId: string): string | undefined {
  const messages = useAssistant.getState().conversation?.messages ?? [];
  const answer = messages.findIndex((message) => message.id === messageId);
  return messages.slice(0, Math.max(answer, 0)).findLast((message) => message.role === "person")?.selection?.text;
}

/** Makes one change. Notes are changed by the window, everything else by the app. */
export async function applyChange(
  messageId: string,
  { id, what }: AssistantChange,
  skip: number[],
): Promise<AssistantChange> {
  if (what.kind !== "notes") return api.applyAssistantChange(messageId, id, skip);
  const { meetingId, spot, markdown } = what;
  const undo = await applyNotesEdit(meetingId, { spot, markdown, before: askedAbout(messageId) });
  try {
    return await api.settleAssistantChange(messageId, id, "applied", undo);
  } catch (cause) {
    // Without a record it could not be undone later, so it is not left there.
    await undoNotesEdit(meetingId, undo).catch(() => undefined);
    throw toAppError(cause);
  }
}

export async function undoChange(
  messageId: string,
  { id, what }: AssistantChange,
): Promise<AssistantChange> {
  if (what.kind !== "notes") return api.undoAssistantChange(messageId, id);
  await undoNotesEdit(what.meetingId, await api.notesChangeUndo(messageId, id));
  return api.settleAssistantChange(messageId, id, "undone");
}
