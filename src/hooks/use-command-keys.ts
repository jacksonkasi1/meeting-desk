import { useEffect } from "react";
import { isDialogOpen } from "@/lib/open-dialog";

/**
 * What ⌘ and a letter do in a small window, before a text hears of it. An
 * action that returns false leaves the keys to the text. Pass the same object.
 */
export function useCommandKeys(actions: Record<string, () => unknown>): void {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!event.metaKey || event.shiftKey || event.altKey || event.ctrlKey) return;
      const action = actions[event.key.toLowerCase()];
      // An open dialog keeps the keyboard.
      if (!action || isDialogOpen() || action() === false) return;
      event.preventDefault();
      event.stopPropagation();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [actions]);
}
