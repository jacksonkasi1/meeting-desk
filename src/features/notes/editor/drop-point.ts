import type { Editor } from "@tiptap/react";
import type { Box } from "@/stores/imports";
import { endOf } from "./insert-block";

export interface DropPoint {
  /** The border between two blocks. */
  pos: number;
  line: Box;
}

const THICK = 2;

/** Between which lines something dropped here is put. */
export function dropPoint({ view, state, schema }: Editor, x: number, y: number): DropPoint {
  const box = view.dom.getBoundingClientRect();
  const at = (pos: number, top: number, { left, width } = box): DropPoint => ({
    pos,
    line: { left, width, top: top - THICK / 2, height: THICK },
  });
  const inside = Math.min(box.right - 1, Math.max(box.left + 1, x));
  const found = y < box.bottom ? view.posAtCoords({ left: inside, top: Math.max(box.top + 1, y) }) : null;
  const end = endOf(state.doc);
  if (!found) {
    const last = view.nodeDOM(state.doc.resolve(end).nodeBefore ? end - (state.doc.resolve(end).nodeBefore?.nodeSize ?? 0) : 0);
    return at(end, end > 0 && last instanceof HTMLElement ? last.getBoundingClientRect().bottom : box.top);
  }
  const whole = found.inside >= 0 ? state.doc.nodeAt(found.inside) : null;
  const $pos = state.doc.resolve(whole?.isAtom ? found.inside : found.pos);
  if (!whole?.isAtom && $pos.depth === 0) return at($pos.pos, y);
  const start = whole?.isAtom ? found.inside : $pos.before();
  const node = whole?.isAtom ? whole : $pos.parent;
  const dom = view.nodeDOM(start);
  if (!(dom instanceof HTMLElement)) return at(end, y);
  const rect = dom.getBoundingClientRect();
  const $start = state.doc.resolve(start);
  const picture = schema.nodes.picture;
  // An entry of a list begins with its words.
  const fits = picture && $start.parent.canReplaceWith($start.index(), $start.index(), picture);
  const above = fits && y < rect.top + rect.height / 2;
  return above ? at(start, rect.top, { ...box, left: rect.left, width: box.right - rect.left }) : at(start + node.nodeSize, rect.bottom, { ...box, left: rect.left, width: box.right - rect.left });
}
