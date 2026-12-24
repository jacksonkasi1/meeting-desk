import { ArrowDown } from "lucide-react";
import { memo, type RefObject, useLayoutEffect } from "react";
import { READING } from "@/components/page";
import { ContextMenu } from "@/components/ui/context-menu";
import { IconButton } from "@/components/ui/icon-button";
import type { LiveLine } from "@/types";
import { LiveLines } from "./live-lines";
import { liveMenu } from "./live-menu";
import { useFollow } from "./use-follow";
import { type LiveTarget, useLiveTarget } from "./use-live-target";

interface LiveFeedProps {
  lines: LiveLine[];
  /** Shown in place of the words until there are some. */
  waiting: string;
  /** Exposes the scroll container so stopping can preserve scroll position. */
  scrollerRef?: RefObject<HTMLDivElement | null>;
  /** The place a source led to. */
  target?: LiveTarget | null;
}

/** Memoised: the recording around it updates ten times a second. */
export const LiveFeed = memo(function LiveFeed({ lines, waiting, scrollerRef, target }: LiveFeedProps) {
  const { ref, away, onScroll, jump, leave } = useFollow(lines);
  const markedMs = useLiveTarget(target ?? null, ref, leave);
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
        data-ask="transcript"
        tabIndex={0}
        onScroll={onScroll}
        className="gutter h-full overflow-y-auto -outline-offset-2"
      >
        <ContextMenu
          label="Passage"
          groupsFor={(clicked) => liveMenu(clicked, lines)}
          className={`${READING} flex min-h-full flex-col pt-5 pb-6`}
        >
          {lines.length > 0 ? (
            <LiveLines lines={lines} markedMs={markedMs} />
          ) : (
            <p role="status" className="m-auto text-center text-reading text-muted">
              {waiting}
            </p>
          )}
        </ContextMenu>
      </div>
      {away && (
        <div className="pointer-events-none absolute inset-x-0 bottom-3 flex justify-center">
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
