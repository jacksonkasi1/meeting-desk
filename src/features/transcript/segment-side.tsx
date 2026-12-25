import { Flag } from "lucide-react";
import { cn } from "@/lib/cn";
import { REVIEW_LABEL } from "@/lib/labels";
import type { Segment, Speaker } from "@/types";
import { PassageTime } from "./passage-time";
import { PlayButton } from "./play-button";
import { SegmentActions } from "./segment-actions";
import type { SegmentHandlers } from "./segment-menu";

interface SegmentSideProps {
  segment: Segment;
  speakers: Speaker[];
  handlers: SegmentHandlers;
  /** The passage has no heading, so its Play button is here. */
  withPlay: boolean;
  /** Keep the reasons in view, for a person who is checking them. */
  showReasons: boolean;
  playing: boolean;
  tabIndex: number;
}

/** Why a passage needs a look. */
export const reasonsOf = ({ review }: Segment): string => review.map((r) => REVIEW_LABEL[r]).join(". ");

const ON_POINT =
  "opacity-0 group-hover:opacity-100 group-focus:opacity-100 group-focus-within:opacity-100 group-has-aria-expanded:opacity-100";

/**
 * The space beside a passage. It holds at most a small flag until the passage
 * is pointed at or focused, and never changes the height of the row. In a narrow
 * page the buttons stand above the end of the passage, clear of its words.
 */
export function SegmentSide(props: SegmentSideProps) {
  const { segment, speakers, handlers, withPlay, showReasons, playing, tabIndex } = props;
  const { review, edited } = segment;
  return (
    <div className="relative w-6 shrink-0 @3xl:w-48">
      {review.length > 0 && !showReasons && (
        <Flag
          aria-hidden
          className="absolute top-2.5 left-0 size-4 text-warn-text @3xl:left-1.5 group-focus-within:opacity-0 group-hover:opacity-0 group-focus:opacity-0 group-has-aria-expanded:opacity-0"
        />
      )}
      <div
        className={cn(
          "absolute -top-6 right-0 flex flex-col items-end @3xl:top-1 @3xl:right-auto @3xl:left-0 @3xl:w-full @3xl:items-start",
          showReasons ? "flex-col-reverse" : !playing && ON_POINT,
        )}
      >
        <div
          className={cn(
            "flex items-center rounded-control bg-raised shadow-pop @3xl:bg-transparent @3xl:shadow-none",
            showReasons && !playing && ON_POINT,
          )}
        >
          <SegmentActions segment={segment} speakers={speakers} handlers={handlers} tabIndex={tabIndex} />
          {withPlay && (
            <>
              <PlayButton segment={segment} play={handlers.play} playing={playing} tabIndex={tabIndex} />
              <span className="px-1.5">
                <PassageTime
                  ms={segment.startMs}
                  onSeek={handlers.seek && (() => handlers.seek?.(segment))}
                  tabIndex={tabIndex}
                />
              </span>
            </>
          )}
        </div>
        <p className={cn("hidden pl-1.5 text-caption @3xl:block", showReasons && "pt-1.5")}>
          <span className="text-warn-text">{reasonsOf(segment)}</span>
          {edited && review.length === 0 && <span className="text-muted">Edited</span>}
        </p>
      </div>
    </div>
  );
}
