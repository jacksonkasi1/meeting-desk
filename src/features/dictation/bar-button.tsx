import type { MouseEvent, ReactNode } from "react";
import { cn } from "@/lib/cn";

interface BarButtonProps {
  /** Accessible name, and what `pointed` calls it. */
  label: string;
  /** Pointed at, for a window in which WebKit does not notice it. */
  pointed?: boolean;
  /** Not to be seen, but there for VoiceOver. */
  unseen?: boolean;
  onPress: () => void;
  className?: string;
  children: ReactNode;
}

/** The keyboard stays where the words will go. */
const keepKeyboard = (event: MouseEvent) => event.preventDefault();

/** A small round button on the dictation bar. */
export function BarButton({ label, pointed, unseen, onPress, className, children }: BarButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      data-point={label}
      data-pointed={pointed || undefined}
      onMouseDown={keepKeyboard}
      onClick={onPress}
      className={unseen ? "sr-only" : cn(
        "flex size-5.5 shrink-0 items-center justify-center rounded-full bg-float-raised text-float-muted transition active:scale-95 data-pointed:bg-float-press data-pointed:text-float-ink [&_svg]:size-3",
        className,
      )}
    >
      {children}
    </button>
  );
}
