import { Check, type LucideIcon } from "lucide-react";
import { cn } from "@/lib/cn";

interface SelectTileProps {
  icon: LucideIcon;
  label: string;
  checked: boolean;
  /** Something in the list is selected, so every row shows its box. */
  selecting: boolean;
}

/**
 * The picture of a row that turns into a box to tick when it is pointed at. The
 * list handles the click, and offers the same in the row's menu.
 */
export function SelectTile({ icon: Icon, label, checked, selecting }: SelectTileProps) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-label={label}
      aria-checked={checked}
      tabIndex={-1}
      data-select
      className="group/tile relative z-10 flex size-9 shrink-0 items-center justify-center rounded-control bg-hover text-ink/80 transition-colors group-hover:bg-press"
    >
      <Icon
        aria-hidden
        strokeWidth={1.75}
        className={cn("size-4 group-hover/tile:hidden", selecting && "hidden")}
      />
      <span
        aria-hidden
        className={cn(
          "size-4.5 items-center justify-center rounded-sm border group-hover/tile:flex",
          selecting ? "flex" : "hidden",
          checked ? "border-accent-solid bg-accent-solid text-white" : "border-line-strong bg-field",
        )}
      >
        {checked && <Check strokeWidth={3} className="size-3" />}
      </span>
    </button>
  );
}
