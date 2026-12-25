import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import type { Range } from "@/lib/find";

interface HighlightProps {
  text: string;
  ranges: Range[];
  /** Index of the range the user is on, when stepping through matches. */
  current?: number;
  /** The word that is being heard, marked more quietly than a match. */
  heard?: Range;
}

const HEARD = "rounded-xs bg-accent/15 text-accent-text";

export function Highlight({ text, ranges, current, heard }: HighlightProps) {
  if (ranges.length === 0 && !heard) return text;
  // Cut where anything begins or ends, so that a match inside the word keeps its colour.
  const cuts = new Set([0, text.length]);
  for (const { start, end } of heard ? [...ranges, heard] : ranges) cuts.add(start).add(end);
  const places = [...cuts].filter((cut) => cut >= 0 && cut <= text.length).sort((a, b) => a - b);
  const parts: ReactNode[] = [];
  places.slice(1).forEach((end, i) => {
    const start = places[i] ?? 0;
    const piece = text.slice(start, end);
    const match = ranges.findIndex((range) => range.start <= start && end <= range.end);
    const isHeard = !!heard && heard.start <= start && end <= heard.end;
    if (match >= 0) {
      const look = match === current ? "bg-(--mark-current) text-(--mark-ink)" : "bg-(--mark) text-ink";
      parts.push(
        <mark key={start} className={cn("rounded-xs", look)}>
          {piece}
        </mark>,
      );
    } else if (isHeard) {
      parts.push(
        <span key={start} data-heard-word className={HEARD}>
          {piece}
        </span>,
      );
    } else {
      parts.push(piece);
    }
  });
  return <>{parts}</>;
}
