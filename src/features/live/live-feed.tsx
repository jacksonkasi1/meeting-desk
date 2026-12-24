import { ArrowDown } from "lucide-react";
import { memo, type RefObject, useLayoutEffect } from "react";
import { COLUMN } from "@/components/page";
import { IconButton } from "@/components/ui/icon-button";
import type { LiveLine } from "@/types";
import { LiveLines } from "./live-lines";
import { useFollow } from "./use-follow";

interface LiveFeedProps {
  lines: LiveLine[];
  /** Shown in place of the words until there are some. */
  waiting: string;
  /** Exposes the scroll container so stopping can preserve scroll position. */
  scrollerRef?: RefObject<HTMLDivElement | null>;
}

/** Memoised: the recording around it updates ten times a second. */
export const LiveFeed = memo(function LiveFeed({ lines, waiting, scrollerRef }: LiveFeedProps) {
  const { ref, away, onScroll, jump } = useFollow(lines);
  useLayoutEffect(() => {
    if (scrollerRef) scrollerRef.current = ref.current;
  }, [scrollerRef, ref]);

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
        <div className={`${COLUMN} flex min-h-full flex-col pt-3 pb-20`}>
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
        <div className="pointer-events-none absolute inset-x-0 bottom-20 flex justify-center">
          <IconButton
            label="Go to the latest"
            onClick={jump}
            className="pointer-events-auto size-9 rounded-full bg-raised text-ink shadow-pop hover:bg-hover"
          >
            <ArrowDown />
          </IconButton>
        </div>
      )}
    </div>
  );
});
