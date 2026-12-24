import type { Editor } from "@tiptap/react";
import type { Node } from "@tiptap/pm/model";
import { closeHistory } from "@tiptap/pm/history";
import type { EditorState, Transaction } from "@tiptap/pm/state";
import { type NoteNode, toBlocks, toDoc } from "@/lib/note-blocks";
import type { AppError, NotesUndo } from "@/types";
import type { NotesEdit } from "@/stores/notes-edits";
import { endOf } from "./insert-block";
import { fromMarkdown } from "./markdown";
import { mark, unmark } from "./marked";
import { cursorOf, rememberPlaces, selectionOf } from "./places";
import { putAfter, putAtCursor, putBlocks, putInstead, putOver } from "./put";
import type { Session } from "./session";
import { swap } from "./swap";
import { findBlock } from "./text-blocks";
import type { Range } from "./touched";

/** As long as the colour takes to fade; see `note-new`. */
const NEW_MS = 2400;

const changed = (message: string): AppError => ({
  code: "invalid_state",
  message,
  action: "Ask again, or change your notes yourself.",
});

const saved = (doc: Node): NoteNode | null => toDoc(toBlocks(doc.toJSON()));

const read = (editor: Editor, doc: unknown): Node =>
  editor.schema.nodeFromJSON(doc ?? { type: "doc", content: [{ type: "paragraph" }] });

/** The change on its own, for a state the editor need not be in. */
function change({ key, editor }: Session, state: EditorState, edit: NotesEdit): { tr: Transaction; range: Range } {
  const { spot, markdown, before } = edit;
  const { schema } = editor;
  const { doc, tr } = state;
  const nodes = fromMarkdown(schema, markdown);
  const atEnd = () => putBlocks(tr, endOf(doc), nodes);
  // The keyboard may never have left the notes.
  if (editor.isFocused) rememberPlaces(key, editor.state.selection);
  const put = (): Range => {
    switch (spot.kind) {
      case "end":
        return atEnd();
      case "cursor": {
        const at = cursorOf(key);
        return at === null ? atEnd() : putAtCursor(tr, Math.min(at, doc.content.size), nodes);
      }
      case "selection": {
        const range = selectionOf(key, doc, before);
        if (!range) throw changed("The words you selected are no longer there as they were.");
        return putOver(tr, range, nodes);
      }
      case "after": {
        const block = findBlock(doc, spot.block, spot.text);
        return block ? putAfter(tr, block, nodes) : atEnd();
      }
      case "replace": {
        const block = findBlock(doc, spot.block, spot.text);
        if (!block) throw changed("This part of your notes has changed since.");
        return putInstead(tr, block, nodes);
      }
    }
  };
  return { range: put(), tr };
}

/** What the document would be after several changes. The editor stays as it is. */
export function afterEdits(session: Session, edits: NotesEdit[]): Node {
  let { state } = session.editor;
  for (const edit of edits) state = state.apply(change(session, state, edit).tr);
  return state.doc;
}

/** Shows a person what is new: brings it into view and colours it for a moment. */
function show(editor: Editor, { from }: Range): void {
  const { node } = editor.view.domAtPos(Math.min(from + 1, editor.state.doc.content.size));
  const element = node instanceof Element ? node : node.parentElement;
  element?.scrollIntoView({ block: "nearest" });
  setTimeout(() => {
    if (!editor.isDestroyed) editor.view.dispatch(unmark(editor.state.tr));
  }, NEW_MS);
}

/** Makes one change that ⌘Z takes back as a whole. */
export function applyEdit(session: Session, edit: NotesEdit): NotesUndo {
  const { editor } = session;
  const before = saved(editor.state.doc);
  const { tr, range } = change(session, editor.state, edit);
  editor.view.dispatch(closeHistory(mark(tr, range, "new")));
  show(editor, range);
  return { before, after: saved(editor.state.doc) };
}

export function undoEdit({ editor }: Session, { before, after }: NotesUndo): void {
  const now = read(editor, saved(editor.state.doc));
  if (!now.eq(read(editor, after && saved(read(editor, after))))) {
    throw { ...changed("Your notes have changed since, so this can't be undone here."), action: "Change them in My thoughts." };
  }
  const { tr } = editor.state;
  if (swap(tr, read(editor, before))) editor.view.dispatch(closeHistory(tr));
}
