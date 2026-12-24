import { Check } from "lucide-react";
import { cn } from "@/lib/cn";

interface SelectTileProps {
  /** When it took place, in front of the row. */
  time: string;
  label: string;
  checked: boolean;
  /** Something in the list is selected, so every row shows its box. */
  selecting: boolean;
}

/**
 * The time of a row, which turns into a box to tick when it is pointed at. The
 * list handles the click, and offers the same in the row's menu.
 */
export function SelectTile({ time, label, checked, selecting }: SelectTileProps) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-label={label}
      aria-checked={checked}
      tabIndex={-1}
      data-select
      className="group/tile relative z-10 flex h-6 w-time shrink-0 items-center self-start text-caption text-muted tabular-nums"
    >
      <span className={cn("whitespace-nowrap group-hover/tile:hidden", selecting && "hidden")}>{time}</span>
      <span
        aria-hidden
        className={cn(
          "size-4.5 items-center justify-center rounded-sm border group-hover/tile:flex",
          selecting ? "flex" : "hidden",
          checked ? "border-accent-solid bg-accent-solid text-white" : "border-line-strong bg-raised",
        )}
      >
        {checked && <Check strokeWidth={3} className="size-3" />}
      </span>
    </button>
  );
}
