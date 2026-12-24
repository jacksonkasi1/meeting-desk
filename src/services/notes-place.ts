import { api } from "@/services/api";
import { quickNotes } from "@/services/quick-notes";
import { type TextKey, textOf } from "@/stores/texts";
import type { NoteFile } from "@/types";

/** Where the pictures and files of a text are kept. */
interface NotesPlace {
  addPicture: (data: string) => Promise<NoteFile>;
  addFile: (path: string) => Promise<NoteFile>;
  picture: (id: string) => Promise<string>;
  saveFile: (id: string) => Promise<unknown>;
}

export function placeOf(key: TextKey): NotesPlace {
  const { part, id } = textOf(key);
  if (part === "quick") {
    return {
      addPicture: (data) => quickNotes.addPicture(id, data),
      addFile: (path) => quickNotes.addFile(id, path),
      picture: (picture) => quickNotes.picture(id, picture),
      saveFile: (file) => quickNotes.saveFile(id, file),
    };
  }
  return {
    addPicture: (data) => api.addNotePicture(id, data),
    addFile: (path) => api.addNoteFile(id, path),
    picture: (picture) => api.notePicture(id, picture),
    saveFile: (file) => api.saveNoteFile(id, file),
  };
}
