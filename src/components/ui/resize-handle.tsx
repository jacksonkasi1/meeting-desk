import type { ResizeControls } from "@/hooks/use-resizable";
import { cn } from "@/lib/cn";

interface ResizeHandleProps extends ResizeControls {
  /** Such as "Width of the preview". */
  label: string;
}

const LINE = "transition-colors group-focus-visible/handle:bg-focus";

/**
 * The edge of a panel that can be dragged. The panel has to be `relative`.
 * The upper edge, which changes a height, shows a short grip in its middle.
 */
export function ResizeHandle({ label, side, resizing, ...controls }: ResizeHandleProps) {
  const upright = side === "top";
  return (
    <div
      role="separator"
      aria-orientation={upright ? "horizontal" : "vertical"}
      aria-label={label}
      tabIndex={0}
      className={cn(
        "group/handle absolute z-10 touch-none focus-visible:outline-none",
        upright ? "inset-x-0 top-0 h-3 cursor-row-resize" : "inset-y-0 w-2 cursor-col-resize",
        side === "left" && "-left-1",
        side === "right" && "-right-1",
      )}
      {...controls}
    >
      <span
        aria-hidden
        className={cn(
          "mx-auto block",
          LINE,
          upright
            ? "mt-1.5 h-1 w-9 rounded-full bg-line-strong/50 group-hover/handle:bg-line-strong"
            : "h-full w-0.5 group-hover/handle:bg-line-strong/50",
          resizing && "bg-focus group-hover/handle:bg-focus",
        )}
      />
    </div>
  );
}
