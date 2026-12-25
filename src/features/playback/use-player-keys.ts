import { useEffect } from "react";
import { togglePlaying } from "./player";

/** What takes the space bar for itself. */
const TAKEN = "input, textarea, select, button, a, [contenteditable], [role=menu], [role=dialog], [role=alertdialog]";

/** The space bar plays and pauses, unless something that uses it has the keyboard. */
export function usePlayerKeys(enabled: boolean): void {
  useEffect(() => {
    if (!enabled) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== " " || event.metaKey || event.ctrlKey || event.altKey || event.repeat) return;
      if (event.defaultPrevented || (event.target as HTMLElement).closest?.(TAKEN)) return;
      // Otherwise the list would scroll by a page.
      event.preventDefault();
      togglePlaying();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [enabled]);
}
