import type { Editor } from "@tiptap/react";
import { useEffect, useEffectEvent } from "react";
import { mark, unmark } from "../editor/marked";

/** The selected words stay coloured while something else has the keyboard, for they are what is meant. */
export function useHeldSelection(editor: Editor) {
  const release = () => {
    if (!editor.isDestroyed) editor.view.dispatch(unmark(editor.state.tr));
  };
  const leave = useEffectEvent(release);
  useEffect(() => () => leave(), []);
  return {
    onFocus: () => {
      const { selection, tr } = editor.state;
      const { from, to } = selection;
      if (from < to) editor.view.dispatch(mark(tr, { from, to }, "held").setMeta("addToHistory", false));
    },
    onBlur: release,
  };
}
