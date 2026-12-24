import type { Editor } from "@tiptap/react";
import { useEffect } from "react";
import { type TextKey, textOf } from "@/stores/texts";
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
    const { meetingId, part } = textOf(key);
    if (part !== "notes") return;
    return showSurface({ meetingId, area: scroller(editor.view.dom), pointAt: (x, y) => dropPoint(editor, x, y) });
  }, [editor, key]);
}
