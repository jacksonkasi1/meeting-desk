import { EditorContent, useEditor } from "@tiptap/react";
import { TEXT_NAME, type TextKey, textOf } from "@/stores/texts";
import { extensionsFor } from "./editor/extensions";

interface ReadOnlyTextProps {
  textKey: TextKey;
  doc: unknown;
}

/** A text that this window may show and not change. It looks as in the editor. */
export default function ReadOnlyText({ textKey, doc }: ReadOnlyTextProps) {
  const editor = useEditor(
    {
      extensions: extensionsFor(textKey),
      content: doc as object,
      editable: false,
      injectCSS: false,
      editorProps: { attributes: { "aria-label": TEXT_NAME[textOf(textKey).part], class: "notes" } },
    },
    [textKey, doc],
  );
  return <EditorContent editor={editor} />;
}
