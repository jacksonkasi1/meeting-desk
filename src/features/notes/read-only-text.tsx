import { EditorContent, useEditor } from "@tiptap/react";
import { useLayoutEffect } from "react";
import type { NoteNode } from "@/lib/note-blocks";
import { TEXT_NAME, type TextKey, textOf } from "@/stores/texts";
import { extensionsFor } from "./editor/extensions";
import { propose } from "./editor/proposal";

interface ReadOnlyTextProps {
  textKey: TextKey;
  doc: unknown;
  /** Another text, whose differences are marked in this one. */
  becomes?: NoteNode;
  label?: string;
}

/** A text that this window may show and not change. It looks as in the editor. */
export default function ReadOnlyText({ textKey, doc, becomes, label = TEXT_NAME[textOf(textKey).part] }: ReadOnlyTextProps) {
  const editor = useEditor(
    {
      extensions: extensionsFor(textKey),
      content: doc as object,
      editable: false,
      injectCSS: false,
      editorProps: { attributes: { "aria-label": label, "aria-readonly": "true", class: "notes" } },
    },
    [textKey, doc, label],
  );
  useLayoutEffect(() => propose(editor, becomes ? editor.schema.nodeFromJSON(becomes) : null), [editor, becomes]);
  return <EditorContent editor={editor} />;
}
