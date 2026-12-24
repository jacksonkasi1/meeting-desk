import { type NoteNode } from "@/lib/note-blocks";
import type { NoteFile, QuickDesk, QuickNoteInfo } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import { fail, found } from "./fail";
import { PICTURE_URL } from "./notes";
import { type MockNote, textOf } from "./quick-notes";
import type { State } from "./state";

const noteOf = (state: State, id: string) => found(state.quick.notes.find((note) => note.id === id && !note.deleted));

const linesOf = (doc: NoteNode | null) => textOf(doc).split("\n").filter((line) => line.trim());

const infoOf = ({ id, doc, updatedAtMs, meetingId }: MockNote, query: string | null = null): QuickNoteInfo => {
  const lines = linesOf(doc);
  const match = query ? lines.find((line) => line.toLowerCase().includes(query.toLowerCase())) : null;
  return { id, title: lines[0] ?? "", updatedAtMs, meetingId, excerpt: match ?? null };
};

const listed = (state: State, query: string | null) =>
  state.quick.notes
    .filter(({ deleted }) => !deleted)
    .toSorted((a, b) => b.updatedAtMs - a.updatedAtMs)
    .map((note) => infoOf(note, query))
    .filter(({ excerpt }) => !query || excerpt !== null);

const full = (note: MockNote) => ({ info: infoOf(note), doc: note.doc, revision: note.revision });

function write(note: MockNote, doc: NoteNode | null): void {
  note.versions.unshift({ version: note.revision, savedAtMs: note.updatedAtMs, doc: note.doc });
  Object.assign(note, { doc: structuredClone(doc), revision: note.revision + 1, updatedAtMs: Date.now() });
  bus.emit("quick-notes-changed");
}

const added = (state: State): string => {
  const id = `p-${state.pictures.size}`;
  state.pictures.set(id, PICTURE_URL);
  return id;
};

export const quickNoteCommands: Commands = {
  quick_notes: (state, { query }) => listed(state, query),
  quick_notes_of: (state, { meetingId }) => listed(state, null).filter((note) => note.meetingId === meetingId),
  quick_note: (state, { id }) => full(noteOf(state, id)),
  new_quick_note: (state) => {
    const id = `q-new-${state.quick.notes.length}`;
    state.quick.notes.push({ id, doc: null, updatedAtMs: Date.now(), meetingId: null, revision: 1, deleted: false, versions: [] });
    bus.emit("quick-notes-changed");
    return id;
  },
  save_quick_note: (state, { id, doc, base }) => {
    const note = noteOf(state, id);
    if (base !== note.revision) fail("invalid_state", "This note was changed in another window.");
    write(note, doc);
    return { info: infoOf(note), revision: note.revision };
  },
  delete_quick_note: (state, { id }) => {
    noteOf(state, id).deleted = true;
    bus.emit("quick-notes-changed");
    return null;
  },
  restore_quick_note: (state, { id }) => {
    found(state.quick.notes.find((note) => note.id === id)).deleted = false;
    bus.emit("quick-notes-changed");
    return null;
  },
  attach_quick_note: (state, { id, meetingId }) => {
    noteOf(state, id).meetingId = meetingId;
    bus.emit("quick-notes-changed");
    return null;
  },
  quick_note_versions: (state, { id }) =>
    noteOf(state, id).versions.map(({ version, savedAtMs, doc }) => ({ version, savedAtMs, excerpt: linesOf(doc)[0] ?? "" })),
  quick_note_version: (state, { id, version }) =>
    structuredClone(found(noteOf(state, id).versions.find((other) => other.version === version)).doc),
  restore_quick_note_version: (state, { id, version }) => {
    const note = noteOf(state, id);
    write(note, found(note.versions.find((other) => other.version === version)).doc);
    return full(note);
  },
  quick_desk: (state) => state.quick.desk,
  save_quick_desk: (state, { desk }: { desk?: QuickDesk }) => {
    state.quick.desk = structuredClone(found(desk));
    return null;
  },
  wanted_quick_note: (state) => {
    const { wanted } = state.quick;
    state.quick.wanted = null;
    return wanted;
  },
  add_quick_note_picture: (state): NoteFile => ({ kind: "picture", id: added(state), width: 640, height: 360 }),
  add_quick_note_file: (state, { path }): NoteFile => ({
    kind: "document",
    id: added(state),
    name: String(path).split("/").at(-1) ?? "",
    bytes: 1_200_000,
  }),
  quick_note_picture: (state, { id }) => found(state.pictures.get(id)),
  save_quick_note_file: () => null,
  open_quick_notes: () => null,
  resize_quick_notes: () => null,
};
