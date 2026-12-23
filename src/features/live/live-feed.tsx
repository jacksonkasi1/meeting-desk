import { ArrowDown } from "lucide-react";
import { memo } from "react";
import { COLUMN } from "@/components/page";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/cn";
import type { LiveLine } from "@/types";
import { LiveLines } from "./live-lines";
import { useFollow } from "./use-follow";

interface LiveFeedProps {
  lines: LiveLine[];
  /** Shown in place of the words until there are some. */
  waiting: string;
}

/** Memoised: the recording around it updates ten times a second. */
export const LiveFeed = memo(function LiveFeed({ lines, waiting }: LiveFeedProps) {
  const { ref, away, onScroll, jump } = useFollow(lines);
  return (
    <div className="relative min-h-0 flex-1">
      <div
        ref={ref}
        role="log"
        // Reading every correction aloud would talk over the meeting.
        aria-live="off"
        aria-label="Live transcript"
        tabIndex={0}
        onScroll={onScroll}
        className="gutter h-full overflow-y-auto -outline-offset-2"
      >
        <div className={cn(COLUMN, "flex min-h-full flex-col pt-2 pb-8")}>
          {lines.length > 0 ? (
            <LiveLines lines={lines} />
          ) : (
            <p role="status" className="m-auto text-center text-reading text-muted">
              {waiting}
            </p>
          )}
        </div>
      </div>
      {away && (
        <div className="pointer-events-none absolute inset-x-0 bottom-3 flex justify-center">
          <Button size="sm" onClick={jump} className="pointer-events-auto shadow-pop">
            <ArrowDown /> Jump to latest
          </Button>
        </div>
      )}
    </div>
  );
});
