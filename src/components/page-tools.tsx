import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { create } from "zustand";

/** The end of the top bar, once it has been drawn. There is one window, so there is one. */
const useSlot = create<{ element: HTMLElement | null }>(() => ({ element: null }));
const setElement = (element: HTMLElement | null) => useSlot.setState({ element });

/** Where the open page puts its small actions. */
export function PageToolsSlot() {
  return <div ref={setElement} className="flex min-w-0 shrink items-center gap-1" />;
}

/** Shows its children in the top bar for as long as the page is open. */
export function PageTools({ children }: { children: ReactNode }) {
  const slot = useSlot((s) => s.element);
  return slot && createPortal(children, slot);
}
