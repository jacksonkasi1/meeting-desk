import { type ClipboardEvent, type KeyboardEvent, type RefObject, useLayoutEffect, useRef } from "react";
import { type EditedBlock, newKey, withoutPicture, withPicture } from "@/lib/note-blocks";
import { pastedPicture } from "@/lib/picture-file";
import { addPicture, editNotes, type NotesDraft } from "@/stores/notes";
import { continueList } from "./insert-text";
import { type Caret, useHistory } from "./use-history";

type Field = HTMLTextAreaElement;

const caretOf = (field: Field): Caret => ({
  key: field.dataset.key ?? "",
  start: field.selectionStart,
  end: field.selectionEnd,
});

/** Editing the notes as one text, though it is made of blocks. */
export function useNoteEditor(
  page: RefObject<HTMLDivElement | null>,
  meetingId: string,
  { blocks, pictures }: NotesDraft,
) {
  const history = useHistory();
  /** Where the caret goes once the changed blocks are on the page. */
  const next = useRef<Caret | null>(null);
  /** Where it was before the change that is being made. */
  const last = useRef<Caret | null>(null);

  const fields = () => [...(page.current?.querySelectorAll("textarea") ?? [])];
  const place = ({ key, start, end }: Caret) => {
    const field = fields().find((f) => f.dataset.key === key);
    field?.focus();
    field?.setSelectionRange(start, end);
  };

  useLayoutEffect(() => {
    if (next.current) place(next.current);
    next.current = null;
  });

  const apply = (changed: EditedBlock[], caret: Caret | null, typing = false) => {
    history.record({ blocks, caret: last.current }, typing);
    next.current = caret;
    editNotes(meetingId, changed);
  };

  const travel = (step: "undo" | "redo", caret: Caret) => {
    const moment = history[step]({ blocks, caret });
    if (!moment) return;
    next.current = moment.caret;
    // A picture that could not be added has nothing to come back to.
    const lost = moment.blocks.filter((b) => b.kind === "picture" && !(b.key in pictures));
    editNotes(
      meetingId,
      lost.reduce((rest, { key }) => withoutPicture(rest, key)?.blocks ?? rest, moment.blocks),
    );
  };

  const remove = (key: string) => {
    const without = withoutPicture(blocks, key);
    if (without) apply(without.blocks, without.caret);
  };

  /** The arrow keys go on into the text on the other side of a picture. */
  const cross = (field: Field, by: 1 | -1) => {
    const all = fields();
    const target = all[all.indexOf(field) + by];
    if (!target) return false;
    const at = by === 1 ? 0 : target.value.length;
    place({ key: target.dataset.key ?? "", start: at, end: at });
    return true;
  };

  const handled = (event: KeyboardEvent<Field>): boolean => {
    const field = event.currentTarget;
    const { value, selectionStart: start, selectionEnd: end } = field;
    if (event.metaKey && !event.altKey && !event.ctrlKey && event.key.toLowerCase() === "z") {
      travel(event.shiftKey ? "redo" : "undo", caretOf(field));
      return true;
    }
    if (event.metaKey || event.shiftKey || event.altKey || event.ctrlKey || start !== end) return false;
    const key = event.key;
    if (key === "Enter") return continueList(field);
    if (start === 0 && (key === "ArrowUp" || key === "ArrowLeft")) return cross(field, -1);
    if (end === value.length && (key === "ArrowDown" || key === "ArrowRight")) return cross(field, 1);
    if (key === "Backspace" && start === 0) {
      const before = blocks[blocks.findIndex((b) => b.key === field.dataset.key) - 1];
      if (before) remove(before.key);
      return before !== undefined;
    }
    return false;
  };

  return {
    remove,
    write: (block: Extract<EditedBlock, { kind: "text" }>, text: string) => {
      const typing = Math.abs(text.length - block.text.length) <= 1;
      apply(blocks.map((b) => (b.key === block.key ? { ...block, text } : b)), null, typing);
    },
    /** Noted before each change, for undo. */
    onBeforeInput: (field: Field) => {
      last.current = caretOf(field);
    },
    onKeyDown: (event: KeyboardEvent<Field>) => {
      last.current = caretOf(event.currentTarget);
      // While a word is being composed, the keys belong to the input method.
      if (!event.nativeEvent.isComposing && handled(event)) event.preventDefault();
    },
    onPaste: (event: ClipboardEvent<Field>) => {
      last.current = caretOf(event.currentTarget);
      const file = pastedPicture(event.clipboardData);
      // Anything else a text field takes as plain text by itself.
      if (!file) return;
      event.preventDefault();
      const picture = newKey();
      const { blocks: changed, after } = withPicture(blocks, last.current, picture);
      void addPicture(meetingId, picture, file);
      apply(changed, { key: after, start: 0, end: 0 });
    },
    /** A click below the text writes at its end, as on paper. */
    writeAtEnd: () => {
      const field = fields().at(-1);
      if (field) place({ key: field.dataset.key ?? "", start: field.value.length, end: field.value.length });
    },
  };
}
