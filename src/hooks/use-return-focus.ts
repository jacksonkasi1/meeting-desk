import { useState } from "react";

/** What had the keyboard; for a menu item, which is about to go, the menu's button. */
function opener(): HTMLElement | null {
  const active = document.activeElement as HTMLElement | null;
  const button = active?.closest('[role="menu"]')?.getAttribute("aria-labelledby");
  return button ? document.getElementById(button) : active;
}

/**
 * For the `onCloseAutoFocus` of a dialog opened from state: Radix returns the
 * keyboard only to its own trigger, and otherwise drops it.
 */
export function useReturnFocus(open: boolean): (event: Event) => void {
  const [last, setLast] = useState<{ open: boolean; from: HTMLElement | null }>({ open: false, from: null });
  // Read while rendering, before a field in the dialog can take the keyboard.
  if (open !== last.open) setLast({ open, from: open ? opener() : last.from });
  return (event) => {
    event.preventDefault();
    // What was deleted took its button with it; the page goes on from there.
    if (last.from?.isConnected) last.from.focus();
    else document.querySelector("main")?.focus({ preventScroll: true });
  };
}
