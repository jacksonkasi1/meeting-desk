import { Flag } from "lucide-react";
import { cn } from "@/lib/cn";
import { clock } from "@/lib/format";
import { REVIEW_LABEL } from "@/lib/labels";
import type { Segment, Speaker } from "@/types";
import { PlayButton } from "./play-button";
import { SegmentActions, type SegmentHandlers } from "./segment-actions";

interface SegmentSideProps {
  segment: Segment;
  speakers: Speaker[];
  handlers: SegmentHandlers;
  /** The passage has no heading, so its time and Play button are here. */
  withTime: boolean;
  /** Keep the reasons in view, for a person who is checking them. */
  showReasons: boolean;
  playing: boolean;
  tabIndex: number;
}

const ON_POINT =
  "opacity-0 group-hover:opacity-100 group-focus:opacity-100 group-focus-within:opacity-100 group-has-aria-expanded:opacity-100";

/**
 * The space beside a passage. It holds at most a small flag until the passage
 * is pointed at or focused, and never changes the height of the row.
 */
export function SegmentSide(props: SegmentSideProps) {
  const { segment, speakers, handlers, withTime, showReasons, playing, tabIndex } = props;
  const { review, edited } = segment;
  return (
    <div className="relative w-48 shrink-0">
      {review.length > 0 && !showReasons && (
        <Flag
          aria-hidden
          className="absolute top-3.5 left-1.5 size-4 text-warn-text group-focus-within:opacity-0 group-hover:opacity-0 group-focus:opacity-0 group-has-aria-expanded:opacity-0"
        />
      )}
      <div className={cn(
          "absolute top-0 left-0 flex w-full flex-col",
          showReasons ? "flex-col-reverse" : !playing && ON_POINT,
        )}
      >
        <div className={cn("flex items-center", showReasons && !playing && ON_POINT)}>
          <SegmentActions segment={segment} speakers={speakers} handlers={handlers} tabIndex={tabIndex} />
          {withTime && (
            <>
              <PlayButton segment={segment} play={handlers.play} playing={playing} tabIndex={tabIndex} />
              <time className="pl-1 text-caption text-muted tabular-nums">{clock(segment.startMs)}</time>
            </>
          )}
        </div>
        <p className={cn("pl-1.5 text-caption", showReasons && "pt-1.5")}>
          <span className="text-warn-text">{review.map((r) => REVIEW_LABEL[r]).join(". ")}</span>
          {edited && review.length === 0 && <span className="text-muted">Edited</span>}
        </p>
      </div>
    </div>
  );
}
