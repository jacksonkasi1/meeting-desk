import { type Editor, useEditorState } from "@tiptap/react";
import { Plus } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { Floating } from "./floating";

/** A quiet "+" beside an empty line, for who does not know about "/". */
export function InsertButton({ editor }: { editor: Editor }) {
  const at = useEditorState({
    editor,
    selector: ({ editor: { state, isFocused, view } }) => {
      const { empty, $from } = state.selection;
      const line = $from.parent.type.name === "paragraph" && $from.depth === 1 && $from.parent.content.size === 0;
      return empty && isFocused && line && !view.composing ? $from.pos : null;
    },
  });
  if (at === null) return null;
  return (
    <Floating editor={editor} label="Insert" at={{ from: at, to: at }} side="left" align="center" bare>
      <IconButton
        label="Insert"
        hint="Insert /"
        tabIndex={-1}
        onClick={() => editor.chain().focus().insertContent("/").run()}
        className="size-6 [&_svg]:size-4"
      >
        <Plus />
      </IconButton>
    </Floating>
  );
}
