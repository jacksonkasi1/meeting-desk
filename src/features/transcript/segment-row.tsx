import { memo } from "react";
import { Highlight } from "@/components/highlight";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/cn";
import type { Range } from "@/lib/find";
import { clock } from "@/lib/format";
import { speakerTint } from "@/lib/speaker-colors";
import type { Segment, Speaker } from "@/types";
import { PlayButton } from "./play-button";
import type { SegmentHandlers } from "./segment-menu";
import { SegmentEditor } from "./segment-editor";
import { reasonsOf, SegmentSide } from "./segment-side";
import { speakerColor, UNKNOWN_LABEL } from "./speakers";

const NO_RANGES: Range[] = [];

interface SegmentRowProps {
  segment: Segment;
  speaker: Speaker | null;
  speakers: Speaker[];
  handlers: SegmentHandlers;
  ranges?: Range[];
  currentRange?: number;
  /** Starts a run of passages by one speaker, so it carries the name. */
  first: boolean;
  showReasons: boolean;
  active: boolean;
  editing: boolean;
  playing: boolean;
  marked: boolean;
  onSave: (id: string, text: string) => void;
  onCancel: (id: string) => void;
}

/** One passage as a speech bubble, under the speaker's name when they begin. */
export const SegmentRow = memo(function SegmentRow(props: SegmentRowProps) {
  const { segment, speaker, speakers, handlers, first, showReasons, active, editing, playing } = props;
  const tabIndex = active ? 0 : -1;
  // Without any speakers, a name on every passage would say nothing.
  const name = speaker?.name ?? (speakers.length > 0 ? UNKNOWN_LABEL : null);
  return (
    <div className={first ? "pt-5" : "pt-1.5"}>
      {first ? (
        <div className="mb-1 flex h-7 items-center gap-2 pl-11 @2xl:pl-14">
          {name && (
            <Tooltip content={name}>
              <span
                className={cn("truncate font-semibold", !speaker && "text-muted")}
                style={speaker ? { color: speakerColor(speaker) } : undefined}
              >
                {name}
              </span>
            </Tooltip>
          )}
          <PlayButton segment={segment} play={handlers.play} playing={playing} tabIndex={tabIndex} />
        </div>
      ) : (
        <span className="sr-only">{name}</span>
      )}
      <div className="relative flex items-start gap-2">
        <time className="w-9 shrink-0 pt-3 @2xl:w-12 text-caption text-muted tabular-nums opacity-0 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100">
          {clock(segment.startMs)}
        </time>
        <div
          className={cn(
            "min-w-0 rounded-card border border-transparent text-reading outline-focus transition-colors group-focus-visible:outline-2",
            speaker ? "px-4 py-2.5" : "px-0 py-2.5",
            (playing || props.marked) && "bg-accent-soft px-4",
            editing && "flex-1 border-focus bg-raised px-4 ring-2 ring-focus/20",
          )}
          style={speaker && !playing && !props.marked && !editing ? speakerTint(speaker.color) : undefined}
        >
          {editing ? (
            <SegmentEditor
              text={segment.text}
              onSave={(text) => props.onSave(segment.id, text)}
              onCancel={() => props.onCancel(segment.id)}
            />
          ) : (
            <p
              data-selectable
              lang={segment.language ?? undefined}
              className="break-words whitespace-pre-wrap"
            >
              <Highlight
                text={segment.text}
                ranges={props.ranges ?? NO_RANGES}
                current={props.currentRange}
              />
            </p>
          )}
        </div>
        {editing ? (
          <p className="hidden w-48 shrink-0 py-3 pl-1.5 text-caption text-muted @3xl:block">
            Return to save, Esc to cancel
          </p>
        ) : (
          <SegmentSide
            segment={segment}
            speakers={speakers}
            handlers={handlers}
            withPlay={!first}
            showReasons={showReasons}
            playing={playing}
            tabIndex={tabIndex}
          />
        )}
      </div>
      {showReasons && segment.review.length > 0 && (
        <p className="pt-1 pl-15 text-caption text-warn-text @2xl:pl-18 @3xl:hidden">{reasonsOf(segment)}</p>
      )}
    </div>
  );
});
