import { Extension } from "@tiptap/react";
import type { EditorState, Transaction } from "@tiptap/pm/state";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";

/** Something being added: what to say, and its room if its size is known. */
export interface Waiting {
  key: string;
  label: string;
  size?: { width: number; height: number };
}

type Change = { add: Waiting; pos: number } | { remove: string };

const KEY = new PluginKey<DecorationSet>("pending");

function room({ label, size }: Waiting): HTMLElement {
  const box = document.createElement("div");
  box.className = "note-pending";
  box.setAttribute("role", "status");
  box.contentEditable = "false";
  box.textContent = label;
  if (size) {
    box.dataset.sized = "";
    box.style.setProperty("--ratio", String(size.width / size.height));
    box.style.setProperty("--own-width", `${size.width}px`);
  }
  return box;
}

/**
 * Keeps a place among the words for what is still being added. It is not part
 * of the notes until it is there, so nothing half done can be saved.
 */
export const Pending = Extension.create({
  name: "pending",
  addProseMirrorPlugins: () => [
    new Plugin<DecorationSet>({
      key: KEY,
      state: {
        init: () => DecorationSet.empty,
        apply(tr, before) {
          const set = before.map(tr.mapping, tr.doc);
          const change = tr.getMeta(KEY) as Change | undefined;
          if (!change) return set;
          const of = "remove" in change ? change.remove : change.add.key;
          const others = set.remove(set.find(undefined, undefined, (spec) => spec.of === of));
          if ("remove" in change) return others;
          const { add, pos } = change;
          // Behind what is put in the same place before it. Another key draws it again.
          const spec = { of, key: `${of}-${add.size ? "sized" : ""}`, side: 1 };
          return others.add(tr.doc, [Decoration.widget(pos, () => room(add), spec)]);
        },
      },
      props: { decorations: (state) => KEY.getState(state) },
    }),
  ],
});

export const keepPlace = (tr: Transaction, pos: number, add: Waiting): Transaction =>
  tr.setMeta(KEY, { add, pos } satisfies Change).setMeta("addToHistory", false);

export const givePlaceUp = (tr: Transaction, key: string): Transaction =>
  tr.setMeta(KEY, { remove: key } satisfies Change);

export const placeOf = (state: EditorState, key: string): number | undefined =>
  KEY.getState(state)?.find(undefined, undefined, (spec) => spec.of === key)[0]?.from;
