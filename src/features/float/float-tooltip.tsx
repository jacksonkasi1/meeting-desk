import { cn } from "@/lib/cn";
import type { FloatPlace } from "@/types";

interface FloatTooltipProps {
  place: FloatPlace;
  name: string;
  /** The keys, or how long a meeting has been recorded. */
  detail: string | null;
}

const SIDE: Record<FloatPlace, string> = {
  bottom: "bottom-full left-1/2 mb-1.5 -translate-x-1/2",
  left: "left-full top-1/2 ml-1.5 -translate-y-1/2",
  right: "right-full top-1/2 mr-1.5 -translate-y-1/2",
};

/** The name of the button that is pointed at, always towards the middle of the screen. */
export function FloatTooltip({ place, name, detail }: FloatTooltipProps) {
  return (
    <span
      aria-hidden
      className={cn(
        "pointer-events-none absolute flex h-8 items-center rounded-full border border-float-line bg-float px-3.5 text-label whitespace-nowrap text-float-ink animate-fade-in",
        SIDE[place],
      )}
    >
      {name}
      {detail && <strong className="ml-1.5 font-semibold tabular-nums">{detail}</strong>}
    </span>
  );
}
