import type { Node } from "@tiptap/pm/model";

/** A block that would go, a block that would stand in its place, or both. */
export interface Difference {
  from: number;
  to: number;
  old?: Node;
  added?: Node;
}

const isBlank = (node?: Node) => !node || (node.type.name === "paragraph" && node.content.size === 0);

/** More than this many pairs to compare is a text that changed as a whole. */
const MOST_PAIRS = 250_000;

/** Positions of what both have, in order, as many as there can be. */
function common(a: readonly Node[], b: readonly Node[]): [number, number][] {
  if (a.length * b.length > MOST_PAIRS) return [];
  const length = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  const at = (i: number, j: number) => length[i]?.[j] ?? 0;
  const same = (i: number, j: number) => !!b[j] && a[i]?.eq(b[j]);
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      (length[i] as number[])[j] = same(i, j) ? at(i + 1, j + 1) + 1 : Math.max(at(i + 1, j), at(i, j + 1));
    }
  }
  const found: [number, number][] = [];
  for (let [i, j] = [0, 0]; i < a.length && j < b.length; ) {
    if (same(i, j)) found.push([i++, j++]);
    else if (at(i + 1, j) >= at(i, j + 1)) i++;
    else j++;
  }
  return found;
}

/** What differs between two documents, block by block. Lists are compared by their entries. */
export function differences(before: Node, after: Node, start = 0): Difference[] {
  const [a, b] = [before.children, after.children];
  const places = a.reduce<number[]>((all, node) => [...all, (all.at(-1) ?? start) + node.nodeSize], [start]);
  const placeOf = (index: number) => places[index] ?? start;
  const found: Difference[] = [];
  let [i, j] = [0, 0];
  for (const [nextA, nextB] of [...common(a, b), [a.length, b.length] as const]) {
    while (i < nextA || j < nextB) {
      const old = i < nextA ? a[i] : undefined;
      const added = j < nextB ? b[j] : undefined;
      const [from, to] = [placeOf(i), placeOf(old ? i + 1 : i)];
      if (old && added && old.sameMarkup(added) && !old.isTextblock && !old.isAtom) {
        found.push(...differences(old, added, from + 1));
      } else if (!isBlank(old) || !isBlank(added)) {
        // An empty line is only there to write on.
        found.push({ from, to, old, added });
      }
      if (old) i++;
      if (added) j++;
    }
    [i, j] = [nextA + 1, nextB + 1];
  }
  return found;
}
