import type { Editor } from "@tiptap/react";
import { closeHistory } from "@tiptap/pm/history";
import type { Node } from "@tiptap/pm/model";
import type { Transaction } from "@tiptap/pm/state";
import type { NoteNode } from "@/lib/note-blocks";
import { mark } from "./marked";
import type { Range } from "./touched";

const LOADED = "loaded";

/** A change that is saved already, because it comes from there. */
export const isLoaded = (tr: Transaction): boolean => tr.getMeta(LOADED) === true;

/** Turns the document into another one, touching only what differs. */
export function swap(tr: Transaction, next: Node): Range | null {
  const start = tr.doc.content.findDiffStart(next.content);
  const end = tr.doc.content.findDiffEnd(next.content);
  if (start === null || !end) return null;
  // Where both ends share the same words, the difference must not overlap itself.
  const overlap = Math.max(0, start - Math.min(end.a, end.b));
  tr.replace(start, end.a + overlap, next.slice(start, end.b + overlap));
  return { from: start, to: end.b + overlap };
}

/** Shows a text from elsewhere. ⌘Z brings back the one before. */
export function showInstead(editor: Editor, doc: NoteNode): void {
  const { state, schema, view } = editor;
  const { tr } = state;
  const range = swap(tr, schema.nodeFromJSON(doc));
  if (range) view.dispatch(closeHistory(mark(tr, range, "new")).setMeta(LOADED, true));
}
