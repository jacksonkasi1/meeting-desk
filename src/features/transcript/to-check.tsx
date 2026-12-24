import { ChevronDown, ChevronUp, Flag } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { Chip } from "./chip";
import type { SegmentFilter } from "./use-segments";

interface ToCheckProps {
  filter: SegmentFilter;
  onStep: (by: 1 | -1) => void;
}

/** Shows only the passages that need a look, or steps through them in place. */
export function ToCheck({ filter, onStep }: ToCheckProps) {
  const { flaggedCount, flaggedOnly, setFlaggedOnly } = filter;
  if (flaggedCount === 0 && !flaggedOnly) return null;
  return (
    <div className="flex shrink-0 items-center gap-0.5">
      <Chip pressed={flaggedOnly} onClick={() => setFlaggedOnly(!flaggedOnly)}>
        <Flag aria-hidden className="size-3.5 text-warn-text" />
        <span className="tabular-nums">
          {flaggedCount.toLocaleString()} <span className="sr-only @xl:not-sr-only">to check</span>
        </span>
      </Chip>
      <IconButton label="Previous flagged passage" onClick={() => onStep(-1)}>
        <ChevronUp />
      </IconButton>
      <IconButton label="Next flagged passage" onClick={() => onStep(1)}>
        <ChevronDown />
      </IconButton>
    </div>
  );
}
