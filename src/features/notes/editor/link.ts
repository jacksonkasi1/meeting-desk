import { InputRule, Mark } from "@tiptap/react";
import { DOMSerializer, type Node as Block, type Schema } from "@tiptap/pm/model";
import { Plugin } from "@tiptap/pm/state";
import { safeAddress, splitLinks } from "@/lib/links";
import { touchedRanges } from "./touched";

const TYPED = /\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)$/;

/**
 * A link in the page has no address of its own, so that nothing but
 * `openLink` can follow it. What is copied has one, for other apps.
 */
export const Link = Mark.create({
  name: "link",
  priority: 1000,
  inclusive: false,

  addAttributes: () => ({
    href: {
      default: null,
      parseHTML: (element: HTMLElement) => safeAddress(element.dataset.href ?? element.getAttribute("href")),
      renderHTML: ({ href }) => ({ "data-href": String(href) }),
    },
  }),

  parseHTML: () => [
    {
      tag: "a",
      getAttrs: (element) =>
        safeAddress(element.dataset.href ?? element.getAttribute("href")) ? null : false,
    },
  ],
  renderHTML: ({ HTMLAttributes }) => ["a", { ...HTMLAttributes, role: "link" }, 0],

  markdownTokenName: "link",
  parseMarkdown: (token, helpers) => {
    const words = helpers.parseInline(token.tokens ?? []);
    const href = safeAddress(token.href);
    return href ? helpers.applyMark("link", words, { href }) : words;
  },

  addInputRules() {
    return [
      new InputRule({
        find: TYPED,
        handler: ({ state, range, match }) => {
          const href = safeAddress(match[2]);
          if (!href || !match[1]) return null;
          state.tr.replaceWith(range.from, range.to, state.schema.text(match[1], [this.type.create({ href })]));
        },
      }),
    ];
  },

  addProseMirrorPlugins() {
    return [
      new Plugin({
        props: { clipboardSerializer: forOtherApps(this.editor.schema) },
        appendTransaction: (transactions, _, state) => {
          const changed = transactions.some((tr) => tr.docChanged && !tr.getMeta("history$"));
          if (!changed || this.editor.view.composing) return null;
          const pasted = transactions.some((tr) => tr.getMeta("paste"));
          const tr = state.tr;
          for (const { from, to } of touchedRanges(transactions)) {
            state.doc.nodesBetween(from, Math.min(to, state.doc.content.size), (node, pos) => {
              if (!node.isTextblock) return true;
              if (node.type.spec.code) return false;
              // Every other kind of content takes one place, as it does here.
              const text = node.textBetween(0, node.content.size, "\ufffc", "\ufffc");
              let at = pos + 1;
              for (const part of splitLinks(text)) {
                const end = at + part.text.length;
                // It ends where it is left, not while it is still being typed.
                const cursor = state.selection.from;
                const typing = !pasted && state.selection.empty && cursor > at && !/\s/.test(text.slice(end - pos - 1, cursor - pos - 1));
                if (part.url && !typing && at <= to && end >= from - 1 && !hasMark(node, at - pos - 1, end - pos - 1)) {
                  tr.addMark(at, end, this.type.create({ href: part.url }));
                }
                at = end;
              }
              return false;
            });
          }
          return tr.docChanged ? tr : null;
        },
      }),
    ];
  },
});

function hasMark(block: Block, from: number, to: number): boolean {
  let found = false;
  block.nodesBetween(from, to, (node) => {
    if (node.marks.some(({ type }) => type.name === "link" || type.name === "code")) found = true;
  });
  return found;
}

function forOtherApps(schema: Schema): DOMSerializer {
  const { nodes, marks } = DOMSerializer.fromSchema(schema);
  return new DOMSerializer(nodes, { ...marks, link: (mark) => ["a", { href: mark.attrs.href }, 0] });
}
