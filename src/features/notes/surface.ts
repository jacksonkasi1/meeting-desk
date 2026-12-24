import type { Box } from "@/stores/imports";
import type { TextKey } from "@/stores/texts";

/** The notes on the screen, for what is dragged over them. */
export interface NotesSurface {
  textKey: TextKey;
  /** The part of the page that scrolls them. */
  area: HTMLElement;
  /** Where something dropped here is put, and the line that shows it. */
  pointAt: (x: number, y: number) => { pos: number; line: Box };
}

let shown: NotesSurface | null = null;

export const notesOnScreen = (): NotesSurface | null => shown;

/** Returns a function for when they leave the screen. */
export function showSurface(surface: NotesSurface): () => void {
  shown = surface;
  return () => {
    if (shown === surface) shown = null;
  };
}
