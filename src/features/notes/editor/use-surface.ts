import type { Editor } from "@tiptap/react";
import { useEffect } from "react";
import { takesFiles, type TextKey } from "@/stores/texts";
import { showSurface } from "../surface";
import { dropPoint } from "./drop-point";

function scroller(element: HTMLElement): HTMLElement {
  for (let at = element.parentElement; at; at = at.parentElement) {
    if (/auto|scroll/.test(getComputedStyle(at).overflowY)) return at;
  }
  return element;
}

/** Lets files be dropped on the notes while they are shown. Other texts take none. */
export function useSurface(editor: Editor, key: TextKey): void {
  useEffect(() => {
    if (!takesFiles(key)) return;
    return showSurface({ textKey: key, area: scroller(editor.view.dom), pointAt: (x, y) => dropPoint(editor, x, y) });
  }, [editor, key]);
}
