import { Extension } from "@tiptap/react";
import type { Transaction } from "@tiptap/pm/state";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import type { Range } from "./touched";

/** `new` fades by itself. `held` stands in for a selection without the keyboard. */
type Look = "new" | "held";

const KEY = new PluginKey<DecorationSet>("marked");

/** Colours a part of the notes for a while without changing it. */
export const Marked = Extension.create({
  name: "marked",
  addProseMirrorPlugins: () => [
    new Plugin<DecorationSet>({
      key: KEY,
      state: {
        init: () => DecorationSet.empty,
        apply(tr, set) {
          const mark = tr.getMeta(KEY) as (Range & { look: Look }) | null | undefined;
          if (mark === undefined) return set.map(tr.mapping, tr.doc);
          if (!mark) return DecorationSet.empty;
          return DecorationSet.create(tr.doc, [Decoration.inline(mark.from, mark.to, { class: `note-${mark.look}` })]);
        },
      },
      props: { decorations: (state) => KEY.getState(state) },
    }),
  ],
});

export const mark = (tr: Transaction, range: Range, look: Look): Transaction =>
  tr.setMeta(KEY, { ...range, look });

export const unmark = (tr: Transaction): Transaction => tr.setMeta(KEY, null).setMeta("addToHistory", false);
