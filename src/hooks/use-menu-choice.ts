import { useRef } from "react";

/**
 * Runs what was chosen once the menu has given the keyboard back, so that a
 * field or dialog it opens keeps it.
 */
export function useMenuChoice() {
  const chosen = useRef<(() => void) | undefined>(undefined);
  return {
    onChoose: (run: (() => void) | undefined) => void (chosen.current = run),
    onCloseAutoFocus: () => {
      const run = chosen.current;
      chosen.current = undefined;
      if (run) queueMicrotask(run);
    },
  };
}
