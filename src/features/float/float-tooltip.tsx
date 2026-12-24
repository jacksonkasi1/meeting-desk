import { cn } from "@/lib/cn";
import type { FloatPlace } from "@/types";

/** Along the edge of the screen the outer ones stay within the window. */
export type TooltipAlign = "start" | "middle" | "end";

interface FloatTooltipProps {
  place: FloatPlace;
  align: TooltipAlign;
  name: string;
  /** Said quietly after it. */
  detail: string | null;
}

const ABOVE: Record<TooltipAlign, string> = {
  start: "left-0",
  middle: "left-1/2 -translate-x-1/2",
  end: "right-0",
};

const SIDE: Record<FloatPlace, string> = {
  bottom: "bottom-full mb-1.5",
  left: "left-full top-1/2 ml-1.5 -translate-y-1/2",
  right: "right-full top-1/2 mr-1.5 -translate-y-1/2",
};

/** The name of the button that is pointed at, always towards the middle of the screen. */
export function FloatTooltip({ place, align, name, detail }: FloatTooltipProps) {
  return (
    <span
      aria-hidden
      className={cn(
        "pointer-events-none absolute rounded-control border border-float-line bg-float px-2 py-0.5 text-caption whitespace-nowrap text-float-ink animate-fade-in",
        SIDE[place],
        place === "bottom" && ABOVE[align],
      )}
    >
      {name}
      {detail && <span className="ml-1.5 text-float-muted tabular-nums">{detail}</span>}
    </span>
  );
}
