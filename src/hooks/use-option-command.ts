import { useEffect } from "react";
import { isDialogOpen } from "@/lib/open-dialog";

/** ⌥⌘ and a letter. By its place on the keyboard, because Option changes what it types. */
export function useOptionCommand(letter: string, enabled: boolean, action: () => void): void {
  useEffect(() => {
    if (!enabled) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (!event.altKey || !event.metaKey || event.ctrlKey || event.shiftKey || event.repeat) return;
      if (event.code !== `Key${letter}` || isDialogOpen()) return;
      event.preventDefault();
      action();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [letter, enabled, action]);
}
