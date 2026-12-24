import type { ComponentProps } from "react";
import { ResizeHandle } from "@/components/ui/resize-handle";
import type { ResizeControls } from "@/hooks/use-resizable";
import { cn } from "@/lib/cn";

interface SidePanelProps extends ComponentProps<"section"> {
  "aria-label": string;
  /** "Width of the Assistant", for the edge that is dragged. */
  widthLabel: string;
  /** False while it slides away. */
  open: boolean;
  /** Takes the whole page instead of standing beside it. */
  full?: boolean;
  /** From `useResizable`. */
  width: number;
  handle: ResizeControls;
}

/**
 * The panel at the right of a page, which makes room for it. In a small window
 * of its own, a `@container/desk`, it lies over the page.
 */
export function SidePanel({ open, full = false, widthLabel, width, handle, className, children, ...props }: SidePanelProps) {
  // What is inside keeps its width, so that nothing in it wraps anew while it slides.
  const size = full ? undefined : { width };
  return (
    <section
      role={full ? "main" : "complementary"}
      tabIndex={-1}
      inert={!open}
      aria-hidden={!open || undefined}
      style={size}
      className={cn(
        "relative flex min-w-0 bg-canvas outline-none",
        full
          ? "flex-1"
          : "max-w-full shrink-0 @max-xl/desk:absolute @max-xl/desk:inset-y-0 @max-xl/desk:right-0 @max-xl/desk:z-20 @max-xl/desk:shadow-pop",
        !full && (open ? "animate-panel-in" : "animate-panel-out"),
        className,
      )}
      {...props}
    >
      {!full && <ResizeHandle label={widthLabel} {...handle} />}
      <div className="flex min-w-0 flex-1 overflow-clip">
        <div style={size} className={full ? "flex min-w-0 flex-1" : "flex shrink-0 border-l border-line"}>
          {children}
        </div>
      </div>
    </section>
  );
}
