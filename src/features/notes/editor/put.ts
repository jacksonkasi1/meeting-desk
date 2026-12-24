import { Fragment, type Node, Slice } from "@tiptap/pm/model";
import type { Transaction } from "@tiptap/pm/state";
import { canJoin } from "@tiptap/pm/transform";
import { asItems, fitsList, isItem, isList } from "./list-items";
import type { TextBlock } from "./text-blocks";
import type { Range } from "./touched";

/** The words, if that is all there is: one paragraph. */
const onlyWords = (nodes: Node[]): Node | null => {
  const [first] = nodes;
  return nodes.length === 1 && first?.type.name === "paragraph" ? first : null;
};

/** Within a quote its words need no other quote around them. */
const unquoted = (parent: Node, nodes: Node[]): Node[] =>
  parent.type.name === "blockquote" ? nodes.flatMap((node) => (node.type === parent.type ? node.children : [node])) : nodes;

/** Puts blocks at a border between blocks. Lists of one kind become one. */
export function putBlocks(tr: Transaction, pos: number, nodes: Node[]): Range {
  tr.insert(pos, nodes);
  const range = { from: pos, to: pos + Fragment.from(nodes).size };
  const joins = (at: number) =>
    isList(tr.doc.resolve(at).nodeBefore) &&
    tr.doc.resolve(at).nodeBefore?.type === tr.doc.resolve(at).nodeAfter?.type &&
    canJoin(tr.doc, at);
  if (joins(range.to)) {
    tr.join(range.to);
    range.to -= 1;
  }
  if (joins(range.from)) {
    tr.join(range.from);
    return { from: range.from - 1, to: range.to - 2 };
  }
  return range;
}

/** Below a block: as further entries of its list, or under the list. */
export function putAfter(tr: Transaction, { pos, node }: TextBlock, nodes: Node[]): Range {
  const $pos = tr.doc.resolve(pos);
  if (isItem($pos.parent) && fitsList(nodes)) {
    return putBlocks(tr, $pos.after(), asItems($pos.parent.type, nodes));
  }
  const outside = isItem($pos.parent) ? $pos.after(1) : pos + node.nodeSize;
  return putBlocks(tr, outside, outside === pos + node.nodeSize ? unquoted($pos.parent, nodes) : nodes);
}

/** Takes a block away, and the entry of a list that it was. */
function removeBlock(tr: Transaction, { pos, node }: TextBlock): Range {
  let $pos = tr.doc.resolve(pos);
  let [from, to] = [pos, pos + node.nodeSize];
  while ($pos.depth > 0 && $pos.parent.childCount === 1) {
    [from, to] = [$pos.before(), $pos.after()];
    $pos = tr.doc.resolve(from);
  }
  const rest = isItem($pos.parent) && from === $pos.start();
  // What was under a removed entry stays, one step further out.
  if (rest) tr.replaceWith($pos.before(), $pos.after(), asItems($pos.parent.type, $pos.parent.children.slice(1)));
  else if ($pos.depth === 0 && tr.doc.childCount === 1) tr.delete(pos + 1, pos + node.nodeSize - 1);
  else tr.delete(from, to);
  return { from, to: from };
}

export function putInstead(tr: Transaction, block: TextBlock, found: Node[]): Range {
  const { pos, node } = block;
  if (found.length === 0) return removeBlock(tr, block);
  const $pos = tr.doc.resolve(pos);
  const nodes = unquoted($pos.parent, found);
  const words = onlyWords(nodes);
  // Corrected words stay what they were: a heading, or an entry with its mark.
  if (words && !node.type.spec.code) return putWords(tr, pos + 1, pos + node.nodeSize - 1, words);
  if (!isItem($pos.parent)) {
    tr.delete(pos, pos + node.nodeSize);
    return putBlocks(tr, pos, nodes);
  }
  const [first, ...more] = asItems($pos.parent.type, nodes);
  if (!first) return { from: pos, to: pos };
  const after = $pos.after();
  if (more.length > 0) tr.insert(after, more);
  tr.replaceWith(pos, pos + node.nodeSize, first.content);
  const grown = first.content.size - node.nodeSize;
  return { from: pos, to: more.length > 0 ? after + grown + Fragment.from(more).size : pos + first.content.size };
}

function putWords(tr: Transaction, from: number, to: number, { content }: Node): Range {
  tr.replaceWith(from, to, content);
  return { from, to: from + content.size };
}

export function putOver(tr: Transaction, { from, to }: Range, nodes: Node[]): Range {
  const $from = tr.doc.resolve(from);
  const $to = tr.doc.resolve(to);
  const words = onlyWords(nodes);
  if (words && $from.sameParent($to) && $from.parent.isTextblock) return putWords(tr, from, to, words);
  if (nodes.length > 0 && $from.parentOffset === 0 && $to.parentOffset === $to.parent.content.size) {
    if ($from.sameParent($to)) return putInstead(tr, { pos: $from.before(), node: $from.parent }, nodes);
    const range = $from.blockRange($to);
    if (range && !isItem(range.parent)) {
      const item = isList(range.parent) ? range.parent.child(range.startIndex).type : null;
      const fitting = item ? asItems(item, nodes) : nodes;
      tr.replaceWith(range.start, range.end, fitting);
      return { from: range.start, to: range.start + Fragment.from(fitting).size };
    }
  }
  const size = tr.doc.content.size;
  tr.replaceRange(from, to, nodes.length > 0 ? Slice.maxOpen(Fragment.from(nodes)) : Slice.empty);
  return { from, to: Math.max(from, to + tr.doc.content.size - size) };
}

/** At the cursor: words into the line, anything else below it. */
export function putAtCursor(tr: Transaction, pos: number, nodes: Node[]): Range {
  const $pos = tr.doc.resolve(pos);
  if (!$pos.parent.isTextblock) return putBlocks(tr, pos, nodes);
  const block = { pos: $pos.before(), node: $pos.parent };
  if ($pos.parent.content.size === 0) return putInstead(tr, block, nodes);
  const words = onlyWords(nodes);
  if (!words) return putAfter(tr, block, nodes);
  const { schema } = tr.doc.type;
  const before = $pos.parent.textBetween(0, $pos.parentOffset, " ", " ");
  const spaced = /\S$/.test(before) ? words.copy(Fragment.from(schema.text(" ")).append(words.content)) : words;
  return putWords(tr, pos, pos, spaced);
}
