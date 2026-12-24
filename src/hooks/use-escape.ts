import { useEffect, useEffectEvent } from "react";
import { isDialogOpen } from "@/lib/open-dialog";

/** Escape closes something wherever the keyboard is, unless a menu or a panel uses the key first. */
export function useEscape(onEscape: () => void): void {
  const run = useEffectEvent(onEscape);
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || event.isComposing || isDialogOpen()) return;
      event.preventDefault();
      run();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
}
