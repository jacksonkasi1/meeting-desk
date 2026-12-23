import { useEffect, useEffectEvent } from "react";

/** Cmd+Z undoes a transcript edit, except in a field, which has its own undo. */
export function useUndoKey(undo: () => void, enabled: boolean): void {
  const run = useEffectEvent(undo);
  useEffect(() => {
    if (!enabled) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key.toLowerCase() !== "z" || !event.metaKey || event.shiftKey) return;
      if ((event.target as HTMLElement).closest("input, textarea")) return;
      event.preventDefault();
      run();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [enabled]);
}
