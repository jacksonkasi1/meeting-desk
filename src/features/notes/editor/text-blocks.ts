import type { Node } from "@tiptap/pm/model";
import { plainWords } from "./markdown";

/** A paragraph, a heading or code, at any depth: a "block" of docs/notes.md. */
export interface TextBlock {
  node: Node;
  pos: number;
}

export function textBlocks(doc: Node): TextBlock[] {
  const found: TextBlock[] = [];
  doc.descendants((node, pos) => {
    if (node.isTextblock) found.push({ node, pos });
    return !node.isTextblock;
  });
  return found;
}

/** The number of the block a place is in. */
export function blockAt(doc: Node, at: number): number | null {
  const index = textBlocks(doc).findIndex(({ node, pos }) => at > pos && at < pos + node.nodeSize);
  return index < 0 ? null : index;
}

/** The block with a number, or where its words are now if it has moved. */
export function findBlock(doc: Node, number: number, text: string): TextBlock | undefined {
  const wanted = plainWords(text);
  const same = ({ node }: TextBlock) => plainWords(node.textBetween(0, node.content.size, "", " ")) === wanted;
  const blocks = textBlocks(doc);
  const there = blocks[number];
  if (there && same(there)) return there;
  if (!wanted) return undefined;
  const distance = (block: TextBlock) => Math.abs(blocks.indexOf(block) - number);
  return blocks.filter(same).sort((a, b) => distance(a) - distance(b))[0];
}
