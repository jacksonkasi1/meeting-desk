import { type Editor, useEditorState } from "@tiptap/react";
import { type KeyboardEvent, useMemo, useState } from "react";
import { type TextKey, textOf } from "@/stores/texts";
import { attempt } from "@/stores/toasts";
import { chooseFiles } from "./attach";
import { type BlockStyle, insertions } from "./block-styles";

/** A slash at the start of a line, and the beginning of what is looked for. */
const ASKED = /^\/([^\s/]*)$/;

const matches = ({ label, also }: BlockStyle, wanted: string) =>
  `${label} ${also ?? ""}`.toLowerCase().split(/[\s-]+/).some((word) => word.startsWith(wanted));

/** What can be put on this line, after typing "/" or a click on "+". */
export function useInsertMenu(editor: Editor, key: TextKey) {
  const styles = useMemo(() => {
    const takesFiles = textOf(key).part === "notes";
    return insertions(takesFiles && (() => void attempt(() => chooseFiles(key))));
  }, [key]);
  const asked = useEditorState({
    editor,
    selector: ({ editor: { state, isFocused, view } }) => {
      const { empty, $from } = state.selection;
      if (!empty || !isFocused || view.composing || $from.parent.type.name !== "paragraph") return null;
      const words = $from.parent.textContent;
      const wanted = $from.parentOffset === words.length ? ASKED.exec(words)?.[1] : undefined;
      return wanted === undefined ? null : { wanted: wanted.toLowerCase(), from: $from.start(), to: $from.pos };
    },
  });
  const [at, setAt] = useState({ wanted: "", index: 0 });
  const [closed, setClosed] = useState<number | null>(null);
  const found = asked ? styles.filter((style) => matches(style, asked.wanted)) : [];
  // Another line, or no slash any more: the next one opens it again.
  if (!asked && closed !== null) setClosed(null);
  const open = asked !== null && asked.from !== closed && found.length > 0;
  const active = asked && at.wanted === asked.wanted ? Math.min(at.index, found.length - 1) : 0;
  const move = (index: number) => setAt({ wanted: asked?.wanted ?? "", index });

  const clear = () => asked && editor.chain().deleteRange({ from: asked.from, to: asked.to }).run();
  const choose = (style: BlockStyle | undefined) => {
    if (!style) return;
    clear();
    style.run(editor);
  };
  const close = () => {
    if (!asked) return;
    // A lone slash was only there to ask.
    if (asked.wanted) setClosed(asked.from);
    else clear();
  };

  const onKey = ({ key, nativeEvent }: KeyboardEvent): boolean => {
    if (!open || nativeEvent.isComposing) return false;
    if (key === "ArrowDown") move((active + 1) % found.length);
    else if (key === "ArrowUp") move((active - 1 + found.length) % found.length);
    else if (key === "Enter" || key === "Tab") choose(found[active]);
    else if (key === "Escape") close();
    else return false;
    return true;
  };
  return { open, at: asked, found, active, move, choose, close, onKey };
}
