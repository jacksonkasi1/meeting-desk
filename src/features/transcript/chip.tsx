import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

interface ChipProps {
  pressed: boolean;
  onClick: () => void;
  children: ReactNode;
}

/** A small filter that stays on until pressed again. */
export function Chip({ pressed, onClick, children }: ChipProps) {
  return (
    <button
      type="button"
      aria-pressed={pressed}
      onClick={onClick}
      className={cn(
        "flex h-8 shrink-0 items-center gap-2 rounded-full px-3 text-label transition-colors",
        pressed ? "bg-accent-soft text-accent-text" : "bg-subtle hover:bg-hover",
      )}
    >
      {children}
    </button>
  );
}
