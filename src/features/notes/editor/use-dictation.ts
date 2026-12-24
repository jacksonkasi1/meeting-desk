import type { Editor } from "@tiptap/react";
import { useEffect } from "react";
import { offerField } from "@/features/dictation/here";
import type { TextKey } from "@/stores/texts";
import { attempt } from "@/stores/toasts";
import { insertSpoken } from "./insert-spoken";
import { withNotes } from "./session";

/** Lets a person speak into this text while it is on the screen. */
export function useDictation(editor: Editor, key: TextKey): void {
  useEffect(
    () =>
      offerField(key, {
        insert: (text) => {
          // Another window may have begun to write it since.
          if (editor.isEditable) insertSpoken(key, editor, text);
          else void attempt(() => withNotes(key, (session) => insertSpoken(key, session.editor, text)));
        },
        hasKeyboard: () => editor.isFocused,
      }),
    [editor, key],
  );
}
