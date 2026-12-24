import type { NoteFile } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import { fail, found } from "./fail";
import { PICTURE_URL } from "./notes";

const isPicture = (path: string) => /\.(png|jpe?g|gif|webp)$/i.test(path);

export const notesCommands: Commands = {
  get_notes_document: (state, { meetingId }) => ({ meetingId, doc: state.notes.get(meetingId) ?? null }),
  save_notes_document: (state, { meetingId, doc }) => {
    if (doc) state.notes.set(meetingId, structuredClone(doc));
    else state.notes.delete(meetingId);
    bus.emit("notes-changed");
    return null;
  },
  add_note_picture: (state, { data }): NoteFile => {
    const id = `p-${state.pictures.size}`;
    state.pictures.set(id, `data:image/png;base64,${data}`);
    return { kind: "picture", id, width: 640, height: 360 };
  },
  add_note_file: (state, { path }): NoteFile => {
    const id = `p-${state.pictures.size}`;
    state.pictures.set(id, PICTURE_URL);
    if (isPicture(path)) return { kind: "picture", id, width: 640, height: 360 };
    return { kind: "document", id, name: String(path).split("/").at(-1) ?? "", bytes: 1_200_000 };
  },
  pick_note_files: () => ["/Users/me/Budget.xlsx"],
  save_note_file: () => null,
  note_picture: (state, { id }) => found(state.pictures.get(id)),
  open_link: (_, { url }) =>
    /^(https?|mailto):/.test(url) ? null : fail("invalid_input", "Only web addresses can be opened."),
};
