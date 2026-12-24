import { type Editor, getMarkRange } from "@tiptap/react";
import { useState } from "react";
import { toAddress } from "@/lib/links";
import { mark, unmark } from "./marked";
import type { Range } from "./touched";

export interface EditedLink extends Range {
  href: string;
}

const typeOf = (editor: Editor) => editor.schema.marks.link;

/** The link the cursor is in. */
export function linkAtCursor(editor: Editor): EditedLink | null {
  const { $from } = editor.state.selection;
  const type = typeOf(editor);
  const range = type && getMarkRange($from, type);
  if (!type || !range) return null;
  const href = $from.marks().find((m) => m.type === type)?.attrs.href ?? $from.nodeAfter?.marks.find((m) => m.type === type)?.attrs.href;
  return href ? { ...range, href: String(href) } : null;
}

export function removeLink(editor: Editor, { from, to }: Range): void {
  const type = typeOf(editor);
  if (type) editor.view.dispatch(editor.state.tr.removeMark(from, to, type));
  editor.commands.focus();
}

/** Typing the address of the selected words, or of a link. */
export function useLinkEditing(editor: Editor) {
  const [link, setLink] = useState<EditedLink | null>(null);

  const start = () => {
    const { selection, tr } = editor.state;
    if (selection.$from.parent.type.spec.code) return;
    const known = linkAtCursor(editor);
    const { from, to } = selection.empty && known ? known : selection;
    if (from < to) editor.view.dispatch(mark(tr, { from, to }, "held").setMeta("addToHistory", false));
    setLink({ from, to, href: known?.href ?? "" });
  };
  const close = () => {
    setLink(null);
    editor.view.dispatch(unmark(editor.state.tr));
    editor.commands.focus();
  };
  /** False when what was typed is no address. */
  const save = (typed: string): boolean => {
    if (!link) return true;
    const type = typeOf(editor);
    const href = toAddress(typed);
    if (typed.trim() && !href) return false;
    const { tr, schema } = editor.state;
    const { from, to } = link;
    if (type) {
      if (from < to) tr.removeMark(from, to, type);
      if (href && from < to) tr.addMark(from, to, type.create({ href }));
      else if (href) tr.insert(from, schema.text(typed.trim(), [type.create({ href })]));
      editor.view.dispatch(tr);
    }
    close();
    return true;
  };
  return { link, start, close, save };
}
