import { type Editor, Extension } from "@tiptap/react";
import { DOMSerializer, type Node } from "@tiptap/pm/model";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { differences } from "./differences";

const KEY = new PluginKey<DecorationSet>("proposal");

/** A block that is not in the text yet. It cannot be written in. */
function drawn(node: Node): HTMLElement {
  const element = DOMSerializer.fromSchema(node.type.schema).serializeNode(node) as HTMLElement;
  element.classList.add("note-proposed");
  element.contentEditable = "false";
  element.querySelectorAll("input").forEach((box) => (box.disabled = true));
  return element;
}

function decorations(doc: Node, after: Node): DecorationSet {
  const found = differences(doc, after).flatMap(({ from, to, old, added }) => [
    ...(old ? [Decoration.node(from, to, { class: "note-old" })] : []),
    ...(added ? [Decoration.widget(to, () => drawn(added), { side: 1, ignoreSelection: true })] : []),
  ]);
  return DecorationSet.create(doc, found);
}

/** Shows what a text would become, inside of it and without changing it. */
export const Proposal = Extension.create({
  name: "proposal",
  addProseMirrorPlugins: () => [
    new Plugin<DecorationSet>({
      key: KEY,
      state: {
        init: () => DecorationSet.empty,
        apply(tr, set) {
          const after = tr.getMeta(KEY) as Node | null | undefined;
          if (after === undefined) return set.map(tr.mapping, tr.doc);
          return after ? decorations(tr.doc, after) : DecorationSet.empty;
        },
      },
      props: { decorations: (state) => KEY.getState(state) },
    }),
  ],
});

/** Null takes it away. */
export function propose(editor: Editor, after: Node | null): void {
  if (editor.isDestroyed) return;
  editor.view.dispatch(editor.state.tr.setMeta(KEY, after).setMeta("addToHistory", false));
}

export const isProposing = (editor: Editor): boolean => (KEY.getState(editor.state)?.find().length ?? 0) > 0;

/** Brings the first difference into view, clear of the tools below. */
export function revealProposal(editor: Editor): void {
  editor.view.dom.querySelector(".note-old, .note-proposed")?.scrollIntoView({ block: "center" });
}
