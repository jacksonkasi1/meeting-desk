import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { create } from "zustand";
import { IconButton } from "@/components/ui/icon-button";
import { PanelIcon } from "@/components/ui/panel-icon";
import { cn } from "@/lib/cn";

/** The far end of the top bar, once it has been drawn. */
const useSlot = create<{ element: HTMLElement | null }>(() => ({ element: null }));
const setElement = (element: HTMLElement | null) => useSlot.setState({ element });

/** Where the page puts the button of its panel at the right, and the first line of that panel. */
export function PanelHeadSlot() {
  return <div ref={setElement} className="flex h-full shrink-0 items-center empty:w-3" />;
}

interface PanelHeadProps {
  /** "calendar", for "Show calendar" and "Hide calendar". */
  name: string;
  shortcut?: string;
  open: boolean;
  onToggle: () => void;
  /** The width the panel has below, such as `w-calendar`. */
  width: string;
  /** The first line of the panel, beside its button. */
  children: ReactNode;
}

/**
 * The button of a panel at the right, at the very end of the top bar whether
 * the panel shows or not, and the panel's first line beside it. The line grows
 * as wide as the panel below at the same pace, so the two read as one.
 */
export function PanelHead({ name, shortcut, open, onToggle, width, children }: PanelHeadProps) {
  const slot = useSlot((s) => s.element);
  if (!slot) return null;
  return createPortal(
    <>
      {/* Room for the button, which lies over the line once that is open. */}
      <div className={cn("h-full shrink-0 transition-[width] duration-panel", open ? "w-3" : "w-12")} />
      <div
        inert={!open}
        className={cn("h-full shrink-0 overflow-clip transition-[width] duration-panel", open ? width : "w-0")}
      >
        <div className={cn("flex h-full items-center gap-2 border-l border-line pr-12 pl-5", width)}>{children}</div>
      </div>
      <IconButton
        label={open ? `Hide ${name}` : `Show ${name}`}
        shortcut={shortcut}
        aria-expanded={open}
        onClick={onToggle}
        className="absolute top-2 right-3 size-titlebar text-muted hover:text-ink aria-expanded:bg-transparent aria-expanded:hover:bg-hover"
      >
        <PanelIcon side="right" open={open} />
      </IconButton>
    </>,
    slot,
  );
}
