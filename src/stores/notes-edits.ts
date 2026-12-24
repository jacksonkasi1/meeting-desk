import type { NotesSpot, NotesUndo } from "@/types";

export interface NotesEdit {
  spot: NotesSpot;
  markdown: string;
}

/** Changes the notes of a meeting, whether they are open or not, and saves them. */
export function applyNotesEdit(_meetingId: string, _edit: NotesEdit): Promise<NotesUndo> {
  return Promise.reject(new Error("not built yet"));
}

/** Puts `before` back. Fails when the notes are no longer as `after` left them. */
export function undoNotesEdit(_meetingId: string, _undo: NotesUndo): Promise<void> {
  return Promise.reject(new Error("not built yet"));
}
