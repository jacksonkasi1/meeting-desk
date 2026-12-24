import type { Node } from "@tiptap/pm/model";
import type { Transaction } from "@tiptap/pm/state";

const paragraph = (tr: Transaction) => tr.doc.type.schema.nodes.paragraph;

/** Puts a block of its own at a place, and ends the words there if it has to. */
export function insertBlock(tr: Transaction, pos: number, node: Node): Transaction {
  const $pos = tr.doc.resolve(Math.min(pos, tr.doc.content.size));
  if (!$pos.parent.isTextblock) return tr.insert($pos.pos, node);
  const { parentOffset, parent } = $pos;
  const container = $pos.node(-1);
  const index = $pos.index(-1);
  const fitsBefore = container.canReplaceWith(index, index, node.type);
  if (parentOffset === 0 && fitsBefore) return tr.insert($pos.before(), node);
  if (parentOffset === parent.content.size || parent.type.spec.code) return tr.insert($pos.after(), node);
  return tr.split($pos.pos).insert($pos.pos + 1, node);
}

/**
 * Where something added at the cursor goes, with the cursor on a line after
 * it, so that writing goes on below. The words around it stay as they are.
 */
export function roomAtCursor(tr: Transaction): number {
  if (!tr.selection.empty) tr.deleteSelection();
  const { $from } = tr.selection;
  if (!$from.parent.isTextblock) return $from.pos;
  if ($from.parent.type.spec.code) return $from.after();
  if ($from.parent.content.size === 0 && $from.depth === 1) return $from.before();
  const type = $from.parentOffset === $from.parent.content.size ? paragraph(tr) : null;
  tr.split($from.pos, 1, type ? [{ type }] : undefined);
  return $from.pos + 1;
}

/** The end of what is written: before a last empty line, which stays the last. */
export function endOf(doc: Node): number {
  const last = doc.lastChild;
  const blank = last?.type.name === "paragraph" && last.content.size === 0;
  return doc.content.size - (blank ? last.nodeSize : 0);
}
