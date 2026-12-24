import type { Editor } from "@tiptap/react";
import type { Node } from "@tiptap/pm/model";
import type { Selection } from "@tiptap/pm/state";
import type { Mappable } from "@tiptap/pm/transform";
import { plainWords } from "./markdown";
import type { Range } from "./touched";

/**
 * Where the cursor was, and what was selected, whenever the keyboard left the
 * notes. A question to the Assistant means one of these, and its answer comes
 * when the person has long moved on.
 */
interface Places {
  cursor: number | null;
  /** Newest last. Only places: the words stay in the notes. */
  selections: Range[];
}

const MAX = 10;
const all = new Map<string, Places>();

const placesOf = (key: string): Places => all.get(key) ?? { cursor: null, selections: [] };

const moved = ({ cursor, selections }: Places, by: Mappable): Places => ({
  cursor: cursor === null ? null : by.map(cursor),
  selections: selections
    .map(({ from, to }) => ({ from: by.map(from, 1), to: by.map(to, -1) }))
    .filter(({ from, to }) => from < to),
});

/** Remembers the places of an editor and moves them along with every change. */
export function followPlaces(key: string, editor: Editor): void {
  editor.on("transaction", ({ transaction, appendedTransactions }) => {
    if (!all.has(key)) return;
    const mapped = [transaction, ...appendedTransactions].reduce((places, tr) => moved(places, tr.mapping), placesOf(key));
    all.set(key, mapped);
  });
  editor.on("blur", () => rememberPlaces(key, editor.state.selection));
}

export function rememberPlaces(key: string, { from, to, head }: Selection): void {
  const { selections } = placesOf(key);
  const others = selections.filter((range) => range.from !== from || range.to !== to);
  all.set(key, {
    cursor: head,
    selections: from === to ? selections : [...others, { from, to }].slice(-MAX),
  });
}

export const cursorOf = (key: string): number | null => placesOf(key).cursor;

/** The last selection, or the one with these words. */
export function selectionOf(key: string, doc: Node, words?: string): Range | undefined {
  const wanted = plainWords(words ?? "");
  return placesOf(key).selections.findLast(
    ({ from, to }) => !wanted || plainWords(doc.textBetween(from, to, " ", " ")) === wanted,
  );
}
