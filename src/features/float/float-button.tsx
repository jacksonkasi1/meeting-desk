import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

interface FloatButtonProps {
  /** What `pointed` calls it. */
  point: string;
  pointed: string | null;
  /** Accessible name, if the words on it are not enough. */
  label?: string;
  onPress: () => void;
  className?: string;
  children: ReactNode;
}

/** A press on the floating control. What is pointed at comes from Rust, not from CSS. */
export function FloatButton({ point, pointed, label, onPress, className, children }: FloatButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      data-point={point}
      data-pointed={pointed === point || undefined}
      onClick={onPress}
      className={cn("flex shrink-0 items-center justify-center transition active:opacity-75", className)}
    >
      {children}
    </button>
  );
}

/** With words on it: on the card and beside the tick. */
export const WORDS = "h-5.5 rounded-full bg-float-raised px-2.5 text-caption font-medium text-float-ink data-pointed:bg-float-press";
