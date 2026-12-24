import { call } from "@/services/api";
import type { NoteFile, QuickDesk, QuickNote, QuickNoteInfo, QuickNoteSaved, QuickNoteVersionInfo } from "@/types";

export const quickNotes = {
  /** Last changed first. Without a query, all of them. */
  list: (query: string | null) => call<QuickNoteInfo[]>("quick_notes", { query }),
  /** Those added to a meeting. */
  of: (meetingId: string) => call<QuickNoteInfo[]>("quick_notes_of", { meetingId }),
  get: (id: string) => call<QuickNote>("quick_note", { id }),
  /** Returns the id of an empty one. */
  add: () => call<string>("new_quick_note"),
  /** `base` is the revision that was on the screen. Another one is refused. */
  save: (id: string, doc: unknown, base: number) => call<QuickNoteSaved>("save_quick_note", { id, doc, base }),
  remove: (id: string) => call<null>("delete_quick_note", { id }),
  bringBack: (id: string) => call<null>("restore_quick_note", { id }),
  /** Null takes it away from its meeting. */
  attach: (id: string, meetingId: string | null) => call<null>("attach_quick_note", { id, meetingId }),
  versions: (id: string) => call<QuickNoteVersionInfo[]>("quick_note_versions", { id }),
  /** All that an earlier one says. Changes nothing. */
  version: (id: string, version: number) => call<unknown>("quick_note_version", { id, version }),
  restoreVersion: (id: string, version: number) =>
    call<QuickNote>("restore_quick_note_version", { id, version }),
  desk: () => call<QuickDesk>("quick_desk"),
  /** An empty note that is not open any more is removed by this. */
  saveDesk: (desk: QuickDesk) => call<null>("save_quick_desk", { desk }),
  /** The note another window asked for, once. */
  wanted: () => call<string | null>("wanted_quick_note"),

  addPicture: (noteId: string, data: string) => call<NoteFile>("add_quick_note_picture", { noteId, data }),
  addFile: (noteId: string, path: string) => call<NoteFile>("add_quick_note_file", { noteId, path }),
  picture: (noteId: string, id: string) => call<string>("quick_note_picture", { noteId, id }),
  saveFile: (noteId: string, id: string) => call<null>("save_quick_note_file", { noteId, id }),
};
