import { memo } from "react";
import { Highlight } from "@/components/highlight";
import { cn } from "@/lib/cn";
import type { Range } from "@/lib/find";
import { clock } from "@/lib/format";
import type { Segment, Speaker } from "@/types";
import { PlayButton } from "./play-button";
import type { SegmentHandlers } from "./segment-actions";
import { SegmentEditor } from "./segment-editor";
import { SegmentSide } from "./segment-side";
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
        <div className="mb-1 flex h-7 items-center gap-2">
          {name && (
            <span
              title={name}
              className={cn("truncate font-semibold", !speaker && "text-muted")}
              style={speaker ? { color: speakerColor(speaker) } : undefined}
            >
              {name}
            </span>
          )}
          <PlayButton segment={segment} play={handlers.play} playing={playing} tabIndex={tabIndex} />
        </div>
      ) : (
        <span className="sr-only">{name}</span>
      )}
      <div className="flex items-start gap-2">
        <time className="w-12 shrink-0 pt-3 text-caption text-muted tabular-nums">
          {clock(segment.startMs)}
        </time>
        <div
          className={cn(
            "min-w-0 rounded-card border border-transparent px-4 py-2.5 text-reading outline-focus transition-colors group-focus-visible:outline-2",
            playing ? "bg-accent-soft" : "bg-subtle",
            editing && "flex-1 border-focus bg-raised ring-2 ring-focus/20",
          )}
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
          <p className="w-48 shrink-0 py-3 pl-1.5 text-caption text-muted">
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
    </div>
  );
});
