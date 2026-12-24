import type { Commands } from "./backend";
import { bus } from "./bus";
import { fail, found } from "./fail";

export const notesCommands: Commands = {
  get_notes: (state, { meetingId }) => ({ meetingId, blocks: state.notes.get(meetingId) ?? [] }),
  save_notes: (state, { meetingId, blocks }) => {
    state.notes.set(meetingId, structuredClone(blocks));
    bus.emit("notes-changed");
    return null;
  },
  add_note_picture: (state, { data }) => {
    const id = `p-${state.pictures.size}`;
    state.pictures.set(id, `data:image/png;base64,${data}`);
    return { kind: "picture", id, width: 640, height: 360 };
  },
  note_picture: (state, { id }) => found(state.pictures.get(id)),
  open_link: (_, { url }) =>
    /^https?:/.test(url) ? null : fail("invalid_input", "Only web addresses can be opened."),
};
