import type { Node, Schema } from "@tiptap/pm/model";
import { api, toAppError } from "@/services/api";
import { placeOf } from "@/services/notes-place";
import { saveNotes } from "@/stores/notes";
import type { TextKey } from "@/stores/texts";
import { notifyError } from "@/stores/toasts";
import type { DroppedItem, NoteFile } from "@/types";
import { endOf, insertBlock, roomAtCursor } from "./insert-block";
import { givePlaceUp, keepPlace, placeOf as keptAt, type Waiting } from "./pending";
import { type Session, withNotes } from "./session";

export interface Addition {
  label: string;
  /** How large a picture is, once that is known. */
  size?: Promise<Waiting["size"]>;
  add: () => Promise<NoteFile>;
}

let made = 0;

const nodeOf = (schema: Schema, { kind, ...attrs }: NoteFile): Node =>
  schema.node(kind === "picture" ? "picture" : "file", attrs);

/** Adds one thing in the place that was kept for it, whatever was written meanwhile. */
async function fill({ editor }: Session, key: string, add: Addition["add"]): Promise<void> {
  try {
    const node = nodeOf(editor.schema, await add());
    const pos = keptAt(editor.state, key) ?? endOf(editor.state.doc);
    editor.view.dispatch(givePlaceUp(insertBlock(editor.state.tr, pos, node), key));
  } catch (cause) {
    editor.view.dispatch(givePlaceUp(editor.state.tr, key).setMeta("addToHistory", false));
    notifyError(toAppError(cause));
  }
}

async function attach(session: Session, pos: number, additions: Addition[]): Promise<void> {
  const { key: text, editor } = session;
  const kept = additions.map(({ add, label, size: measured }) => {
    const key = `added-${++made}`;
    editor.view.dispatch(keepPlace(editor.state.tr, pos, { key, label }));
    void measured?.then((size) => {
      const place = editor.isDestroyed || !size ? undefined : keptAt(editor.state, key);
      if (place !== undefined) editor.view.dispatch(keepPlace(editor.state.tr, place, { key, label, size }));
    });
    return { key, add };
  });
  // One after the other, but no save waits for them: reading a file can take long.
  for (const { key, add } of kept) await fill(session, key, add);
  await saveNotes(text);
}

/** Adds something where the cursor is. */
export const attachHere = (key: TextKey, addition: Addition): Promise<void> =>
  withNotes(key, (session) => {
    const { state, view } = session.editor;
    const tr = state.tr;
    const pos = roomAtCursor(tr);
    if (tr.docChanged) view.dispatch(tr.scrollIntoView());
    return attach(session, pos, [addition]);
  });

const asAddition = (key: TextKey, { kind, name, path }: Omit<DroppedItem, "kind"> & { kind?: DroppedItem["kind"] }): Addition => ({
  label: kind === "picture" ? "Adding picture…" : `Adding ${name}…`,
  add: () => placeOf(key).addFile(path),
});

/** Adds dropped pictures, documents and links at a place, or at the end. */
export const addDropped = (key: TextKey, items: DroppedItem[], at: number | null): Promise<void> =>
  withNotes(key, async (session) => {
    const { editor } = session;
    const { schema } = editor;
    let pos = at ?? endOf(editor.state.doc);
    const links = items.filter(({ kind }) => kind === "link");
    if (links.length > 0) {
      const lines = links.map(({ name, path }) =>
        schema.node("paragraph", null, schema.text(name || path, [schema.mark("link", { href: path })])),
      );
      editor.view.dispatch(editor.state.tr.insert(pos, lines));
      pos += lines.reduce((size, line) => size + line.nodeSize, 0);
    }
    const files = items.filter(({ kind }) => kind !== "link");
    await attach(session, pos, files.map((item) => asAddition(key, item)));
  });

/** Lets a person choose pictures and documents, and adds them at the cursor. */
export async function chooseFiles(key: TextKey): Promise<void> {
  const paths = await api.pickNoteFiles();
  if (paths.length === 0) return;
  await withNotes(key, (session) => {
    const { state, view } = session.editor;
    const tr = state.tr;
    const pos = roomAtCursor(tr);
    if (tr.docChanged) view.dispatch(tr);
    const named = paths.map((path) => ({ path, name: path.split("/").at(-1) ?? path }));
    return attach(session, pos, named.map((item) => asAddition(key, item)));
  });
}
