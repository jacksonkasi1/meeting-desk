import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import type { Range } from "@/lib/find";

interface HighlightProps {
  text: string;
  ranges: Range[];
  /** Index of the range the user is on, when stepping through matches. */
  current?: number;
}

export function Highlight({ text, ranges, current }: HighlightProps) {
  if (ranges.length === 0) return text;
  const parts: ReactNode[] = [];
  let from = 0;
  ranges.forEach(({ start, end }, index) => {
    parts.push(
      text.slice(from, start),
      <mark
        key={start}
        className={cn(
          "rounded-xs",
          index === current
            ? "bg-(--mark-current) text-(--mark-ink)"
            : "bg-(--mark) text-ink",
        )}
      >
        {text.slice(start, end)}
      </mark>,
    );
    from = end;
  });
  parts.push(text.slice(from));
  return <>{parts}</>;
}
