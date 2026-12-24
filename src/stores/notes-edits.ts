import { saveNotes } from "@/stores/notes";
import type { NotesSpot, NotesUndo } from "@/types";

export interface NotesEdit {
  spot: NotesSpot;
  markdown: string;
  /** What is to be replaced. Tells one selection from a later one. */
  before?: string;
}

// The editor is loaded when it is first needed.
const editor = () =>
  Promise.all([import("@/features/notes/editor/session"), import("@/features/notes/editor/notes-edit")]);

/** Changes the notes of a meeting, whether they are open or not, and saves them. */
export async function applyNotesEdit(meetingId: string, edit: NotesEdit): Promise<NotesUndo> {
  const [{ withNotes }, { applyEdit }] = await editor();
  const undo = await withNotes(meetingId, (session) => applyEdit(session, edit));
  await saveNotes(meetingId);
  return undo;
}

/** Puts `before` back. Fails when the notes are no longer as `after` left them. */
export async function undoNotesEdit(meetingId: string, undo: NotesUndo): Promise<void> {
  const [{ withNotes }, { undoEdit }] = await editor();
  await withNotes(meetingId, (session) => undoEdit(session, undo));
  await saveNotes(meetingId);
}
