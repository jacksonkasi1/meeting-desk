import type { Node } from "@tiptap/pm/model";
import { api } from "@/services/api";
import { useAssistant } from "@/stores/assistant-state";
import type { NotesEdit } from "@/stores/notes-edits";
import { type TextKey, textOf } from "@/stores/texts";
import { afterEdits } from "../editor/notes-edit";
import { sessionOf } from "../editor/session";

/** The document with these proposed changes made. Nothing is changed. */
export async function afterChanges(key: TextKey, messageId: string, ids: string[]): Promise<Node | null> {
  const { conversation } = useAssistant.getState();
  const messages = conversation?.messages ?? [];
  const at = messages.findIndex(({ id }) => id === messageId);
  const wanted = messages[at]?.changes.filter(({ id }) => ids.includes(id)).map(({ what }) => what) ?? [];
  const session = sessionOf(key);
  if (textOf(key).part === "notes") {
    const before = messages.slice(0, at).findLast(({ role }) => role === "person")?.selection?.text;
    const edits = wanted.flatMap((what): NotesEdit[] => (what.kind === "notes" ? [{ ...what, before }] : []));
    return afterEdits(session, edits);
  }
  const change = wanted.find((what) => what.kind === "summary");
  if (change?.kind !== "summary") return null;
  const doc = await api.previewSummary(change.meetingId, change.after);
  return session.editor.schema.nodeFromJSON(doc);
}
