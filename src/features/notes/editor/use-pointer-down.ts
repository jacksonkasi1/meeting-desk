import type { Editor } from "@tiptap/react";
import { useEffect, useState } from "react";

/** While the button is held in the notes, so that nothing appears under a selection being made. */
export function usePointerDown(editor: Editor): boolean {
  const [down, setDown] = useState(false);
  useEffect(() => {
    const press = (event: Event) => {
      if (editor.view.dom.contains(event.target as Node)) setDown(true);
    };
    const release = () => setDown(false);
    window.addEventListener("pointerdown", press);
    window.addEventListener("pointerup", release);
    window.addEventListener("pointercancel", release);
    window.addEventListener("dragend", release);
    return () => {
      window.removeEventListener("pointerdown", press);
      window.removeEventListener("pointerup", release);
      window.removeEventListener("pointercancel", release);
      window.removeEventListener("dragend", release);
    };
  }, [editor]);
  return down;
}
