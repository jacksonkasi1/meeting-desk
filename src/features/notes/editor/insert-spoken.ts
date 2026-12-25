import type { Editor } from "@tiptap/react";
import { closeHistory } from "@tiptap/pm/history";
import { Fragment, type Node, Slice } from "@tiptap/pm/model";
import { Selection, TextSelection, type Transaction } from "@tiptap/pm/state";
import { watchCorrection } from "@/features/dictation/corrections";
import { spaced } from "@/features/dictation/spacing";
import type { TextKey } from "@/stores/texts";
import { fromMarkdown } from "./markdown";
import { cursorOf, rememberPlaces } from "./places";
import { isLoaded } from "./swap";

/** Where a person writes: the cursor, or the end if there never was one. */
function placeOf(key: TextKey, { isFocused, state }: Editor): { from: number; to: number } {
  const { doc, selection } = state;
  const at = isFocused ? selection.head : cursorOf(key);
  if (at === null) {
    const { from } = Selection.atEnd(doc);
    return { from, to: from };
  }
  // Selected words are replaced, as by typing.
  if (selection instanceof TextSelection && selection.head === at) return { from: selection.from, to: selection.to };
  // Beside a picture there is no line to write on, but there is one below it.
  const { from } = Selection.near(doc.resolve(Math.min(at, doc.content.size)));
  return { from, to: from };
}

const inLine = (doc: Node, from: number, to: number): string => doc.textBetween(from, to, " ", " ");

/** A line of its own needs an empty one before it, except in a list. */
const asParagraphs = (text: string): string => text.replace(/\n(?!\n|\s*(?:[-*]|\d+[.)])\s)/g, "\n\n");

function put(tr: Transaction, text: string, { from, to }: { from: number; to: number }): boolean {
  if (text.trim().includes("\n")) {
    const nodes = fromMarkdown(tr.doc.type.schema, asParagraphs(text.trim()));
    if (nodes.length > 0) {
      tr.replaceRange(from, to, Slice.maxOpen(Fragment.from(nodes)));
      return true;
    }
  }
  const [$from, $to] = [tr.doc.resolve(from), tr.doc.resolve(to)];
  const words = spaced(inLine(tr.doc, $from.start(), from), text, inLine(tr.doc, to, $to.end()));
  if (words) tr.insertText(words, from, to);
  return Boolean(words);
}

/** Follows the words from here on, wherever the text around them moves them. */
function watch(editor: Editor, from: number, to: number): void {
  let place: { from: number; to: number } | null = { from, to };
  const follow = ({ transaction }: { transaction: Transaction }) => {
    if (isLoaded(transaction)) place = null;
    // What is typed at either end belongs to them: it may be a word written anew.
    if (place) place = { from: transaction.mapping.map(place.from, -1), to: transaction.mapping.map(place.to, 1) };
  };
  const read = () =>
    place && !editor.isDestroyed ? editor.state.doc.textBetween(place.from, place.to, "\n", " ") : null;
  editor.on("transaction", follow);
  watchCorrection(read() ?? "", read, () => editor.off("transaction", follow));
}

/** Puts dictated words where a person writes. ⌘Z takes them back as a whole. */
export function insertSpoken(key: TextKey, editor: Editor, text: string): void {
  const { tr } = editor.state;
  const place = placeOf(key, editor);
  if (!put(tr, text, place)) return;
  tr.setSelection(TextSelection.create(tr.doc, tr.mapping.map(place.to)));
  editor.view.dispatch(closeHistory(tr.scrollIntoView()));
  // What is typed next is a step of its own.
  editor.view.dispatch(closeHistory(editor.state.tr));
  rememberPlaces(key, editor.state.selection);
  watch(editor, tr.mapping.map(place.from, -1), tr.mapping.map(place.to, 1));
}
