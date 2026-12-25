import { type KeyboardEvent, type Ref, useMemo } from "react";
import { READING } from "@/components/page";
import { ContextMenu } from "@/components/ui/context-menu";
import { cn } from "@/lib/cn";
import type { Away } from "@/features/playback/follow";
import type { Segment, Speaker } from "@/types";
import { type SegmentHandlers, segmentMenu } from "./segment-menu";
import { SegmentRow } from "./segment-row";
import type { TranscriptSearch } from "./use-search";
import { type SegmentListHandle, useVirtualRows } from "./use-virtual-rows";

interface SegmentListProps {
  ref: Ref<SegmentListHandle>;
  segments: Segment[];
  /** The passages that carry their speaker's name. */
  starts: ReadonlySet<string>;
  speakers: Speaker[];
  handlers: SegmentHandlers;
  search: TranscriptSearch;
  showReasons: boolean;
  activeId: string | null;
  editingId: string | null;
  playingId: string | null;
  /** The passage being heard, and what to do when a person scrolls away from it. */
  heardId: string | null;
  onAway: (away: Away) => void;
  /** Room below the last passage for the player that lies over the list. */
  underPlayer: boolean;
  /** The passage a link just led to. */
  markedId: string | null;
  onActive: (id: string) => void;
  onSave: (id: string, text: string) => void;
  onCancel: (id: string) => void;
}

export function SegmentList(props: SegmentListProps) {
  const { segments, starts, speakers, handlers, search, activeId, editingId, playingId, onActive } = props;
  const byId = useMemo(() => new Map(speakers.map((s) => [s.id, s])), [speakers]);
  const { scroller, virtualizer, activeIndex, focus } = useVirtualRows(props);

  const onKeyDown = (event: KeyboardEvent, segment: Segment, index: number) => {
    // Keys pressed in the row's buttons or editor belong to them.
    if (event.target !== event.currentTarget || event.metaKey || event.ctrlKey || event.altKey) return;
    const keys: Record<string, () => void> = {
      ArrowDown: () => focus(index + 1),
      ArrowUp: () => focus(index - 1),
      Home: () => focus(0),
      End: () => focus(segments.length - 1),
      Enter: () => handlers.edit(segment),
      c: () => handlers.copy(segment),
      f: () => handlers.flag(segment),
      p: () => handlers.play?.(segment),
    };
    const action = keys[event.key];
    if (!action) return;
    event.preventDefault();
    action();
  };

  const groupsFor = (target: HTMLElement) => {
    const row = target.closest<HTMLElement>("[data-segment-id]");
    const segment = segments.find((s) => s.id === row?.dataset.segmentId);
    if (!segment) return null;
    // The keyboard comes back here when the menu closes.
    row?.focus({ preventScroll: true });
    return segmentMenu(segment, speakers, handlers, segment.id === playingId);
  };

  return (
    <div
      ref={scroller}
      data-testid="transcript-scroller"
      data-ask="transcript"
      className="gutter min-h-0 flex-1 overflow-y-auto"
    >
      <ContextMenu label="Passage" groupsFor={groupsFor} className={cn(READING, props.underPlayer ? "pb-24" : "pb-10")}>
        <div
          role="list"
          aria-label="Transcript"
          className="relative"
          style={{ height: virtualizer.getTotalSize() }}
        >
          {virtualizer.getVirtualItems().map(({ index, key, start }) => {
            const segment = segments[index];
            if (!segment) return null;
            const isMatch = search.match?.segmentId === segment.id;
            return (
              <div
                key={key}
                ref={virtualizer.measureElement}
                role="listitem"
                data-index={index}
                data-segment-id={segment.id}
                aria-setsize={segments.length}
                aria-posinset={index + 1}
                aria-current={segment.id === props.heardId || undefined}
                tabIndex={index === activeIndex ? 0 : -1}
                onFocus={() => segment.id !== activeId && onActive(segment.id)}
                onKeyDown={(event) => onKeyDown(event, segment, index)}
                // The bubble shows the focus instead of the whole row.
                className="group absolute inset-x-0 top-0 outline-none"
                style={{ transform: `translateY(${start}px)` }}
              >
                <SegmentRow
                  segment={segment}
                  speaker={(segment.speakerId && byId.get(segment.speakerId)) || null}
                  speakers={speakers}
                  handlers={handlers}
                  ranges={search.ranges.get(segment.id)}
                  currentRange={isMatch ? search.match?.nth : undefined}
                  first={starts.has(segment.id)}
                  showReasons={props.showReasons}
                  active={index === activeIndex}
                  editing={segment.id === editingId}
                  playing={segment.id === playingId}
                  heard={segment.id === props.heardId}
                  marked={segment.id === props.markedId}
                  onSave={props.onSave}
                  onCancel={props.onCancel}
                />
              </div>
            );
          })}
        </div>
      </ContextMenu>
    </div>
  );
}
