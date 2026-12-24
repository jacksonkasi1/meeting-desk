import type { Node } from "@tiptap/pm/model";
import { differences } from "../editor/differences";

/** With less in common than this, marks would cross out one whole text and show another. */
const LEAST_IN_COMMON = 0.25;

/** Neither a line through them nor a colour shows that these come or go. */
const DRAWN = new Set(["picture", "file"]);

function holdsDrawn(node: Node): boolean {
  let found = DRAWN.has(node.type.name);
  node.descendants((inner) => {
    found ||= DRAWN.has(inner.type.name);
    return !found;
  });
  return found;
}

/** Whether it helps to mark in the present text what an earlier one would change. */
export function isComparable(now: Node, earlier: Node): boolean {
  const found = differences(now, earlier);
  if (found.some(({ old, added }) => (old && holdsDrawn(old)) || (added && holdsDrawn(added)))) return false;
  const changed = found.reduce((size, { added }) => size + (added?.nodeSize ?? 0), 0);
  return earlier.content.size - changed >= earlier.content.size * LEAST_IN_COMMON;
}
