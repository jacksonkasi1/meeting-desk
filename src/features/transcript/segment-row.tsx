import { memo } from "react";
import { Highlight } from "@/components/highlight";
import { Tooltip } from "@/components/ui/tooltip";
import { HeardText } from "@/features/playback/heard-text";
import { cn } from "@/lib/cn";
import type { Range } from "@/lib/find";
import { speakerTint } from "@/lib/speaker-colors";
import type { Segment, Speaker } from "@/types";
import { PassageTime } from "./passage-time";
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
  /** It is being heard, in the recording of the meeting or on its own. */
  heard: boolean;
  marked: boolean;
  onSave: (id: string, text: string) => void;
  onCancel: (id: string) => void;
}

/** One passage as a speech bubble, under the speaker's name when they begin. */
export const SegmentRow = memo(function SegmentRow(props: SegmentRowProps) {
  const { segment, speaker, speakers, handlers, first, showReasons, active, editing, playing } = props;
  const tabIndex = active ? 0 : -1;
  const lit = playing || props.heard || props.marked;
  const ranges = props.ranges ?? NO_RANGES;
  // Without any speakers, a name on every passage would say nothing.
  const name = speaker?.name ?? (speakers.length > 0 ? UNKNOWN_LABEL : null);
  return (
    <div className={first ? "pt-4" : "pt-1"}>
      {first ? (
        <div className="mb-1 flex h-6 items-center gap-2 pl-1.5">
          {name && (
            <Tooltip content={name}>
              <span
                className={cn("truncate text-label font-semibold", !speaker && "text-muted")}
                style={speaker ? { color: speakerColor(speaker) } : undefined}
              >
                {name}
              </span>
            </Tooltip>
          )}
          <PassageTime
            ms={segment.startMs}
            onSeek={handlers.seek && (() => handlers.seek?.(segment))}
            tabIndex={tabIndex}
          />
          <PlayButton segment={segment} play={handlers.play} playing={playing} tabIndex={tabIndex} />
        </div>
      ) : (
        <span className="sr-only">{name}</span>
      )}
      <div className="relative flex items-start gap-2">
        <div
          className={cn(
            "min-w-0 rounded-card border border-transparent text-reading outline-focus transition-colors group-focus-visible:outline-2",
            speaker ? "px-3 py-2" : "px-1.5 py-1",
            lit && "bg-accent-soft px-3 py-2",
            editing && "flex-1 border-focus bg-raised px-3 py-2 ring-2 ring-focus/20",
          )}
          style={speaker && !lit && !editing ? speakerTint(speaker.color) : undefined}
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
              {props.heard ? (
                <HeardText segment={segment} ranges={ranges} current={props.currentRange} />
              ) : (
                <Highlight text={segment.text} ranges={ranges} current={props.currentRange} />
              )}
            </p>
          )}
        </div>
        {editing ? (
          <p className="hidden w-48 shrink-0 py-2.5 pl-1.5 text-caption text-muted @3xl:block">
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
        <p className="pt-1 pl-3 text-caption text-warn-text @3xl:hidden">{reasonsOf(segment)}</p>
      )}
    </div>
  );
});
