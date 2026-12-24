import type { Editor } from "@tiptap/react";
import type { MouseEvent } from "react";
import { openNotes, useNotesStore } from "@/stores/notes";
import type { TextKey } from "@/stores/texts";
import { attempt } from "@/stores/toasts";

/** One window at a time writes a text. In the others a click takes it over. */
export function useWritable(editor: Editor, key: TextKey) {
  const writable = useNotesStore((s) => s.drafts[key]?.writable ?? true);

  /** With the cursor where the click was, or else at the end. Nothing in the text hears of the click. */
  const takeBack = (event?: MouseEvent) => {
    event?.preventDefault();
    event?.stopPropagation();
    const at = event && editor.view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos;
    void attempt(async () => {
      await openNotes(key);
      if (!editor.isDestroyed && editor.isEditable) editor.commands.focus(at ?? "end");
    });
  };
  return { writable, takeBack };
}
