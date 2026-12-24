import type { ResizeControls } from "@/hooks/use-resizable";
import { cn } from "@/lib/cn";

interface ResizeHandleProps extends ResizeControls {
  /** Such as "Width of the preview". */
  label: string;
}

/** The edge of a panel that can be dragged. The panel has to be `relative`. */
export function ResizeHandle({ label, side, resizing, ...controls }: ResizeHandleProps) {
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      tabIndex={0}
      className={cn(
        "group/handle absolute inset-y-0 z-10 w-2 cursor-col-resize touch-none focus-visible:outline-none",
        side === "left" ? "-left-1" : "-right-1",
      )}
      {...controls}
    >
      <span
        aria-hidden
        className={cn(
          "mx-auto block h-full w-0.5 transition-colors group-hover/handle:bg-line-strong/50 group-focus-visible/handle:bg-focus",
          resizing && "bg-focus group-hover/handle:bg-focus",
        )}
      />
    </div>
  );
}
