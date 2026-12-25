import { ArrowDown, ArrowUp, Filter } from "lucide-react";
import { type ComponentProps, type RefObject, useState } from "react";
import { EmptyState } from "@/components/empty-state";
import { READING } from "@/components/page";
import { Button } from "@/components/ui/button";
import type { Away } from "@/features/playback/follow";
import { PlayerBar } from "@/features/playback/player-bar";
import type { Meeting } from "@/types";
import { Banners } from "./banners";
import { SegmentList } from "./segment-list";
import { SpeakerStrip } from "./speaker-strip";
import type { SegmentFilter } from "./use-segments";
import type { SegmentListHandle } from "./use-virtual-rows";

type ListProps = Omit<
  ComponentProps<typeof SegmentList>,
  "ref" | "segments" | "starts" | "showReasons" | "onAway" | "underPlayer"
>;

interface TranscriptPanelProps extends ListProps {
  ref: RefObject<SegmentListHandle | null>;
  meeting: Meeting;
  filter: SegmentFilter;
  /** Moves the sound of the meeting. Null when its audio is gone: then there is no player. */
  onSeek: ((ms: number) => void) | null;
}

/** Who spoke, and what they said, and below it the recording to hear it again. */
export function TranscriptPanel({ ref, meeting, filter, onSeek, ...list }: TranscriptPanelProps) {
  const { visible, starts, flaggedOnly, flaggedCount } = filter;
  const [away, setAway] = useState<Away>(null);
  const Arrow = away === "up" ? ArrowUp : ArrowDown;
  return (
    <>
      <div className="gutter shrink-0 overflow-hidden">
        <div className={`${READING} pt-3 pb-2`}>
          <Banners meeting={meeting} />
          <SpeakerStrip speakers={list.speakers} filter={filter} />
        </div>
      </div>
      {visible.length === 0 ? (
        <EmptyState
          icon={Filter}
          title={flaggedOnly && flaggedCount === 0 ? "Nothing left to check" : "No passages match"}
          actions={<Button onClick={filter.reset}>Show all</Button>}
        />
      ) : (
        <SegmentList
          {...list}
          ref={ref}
          segments={visible}
          starts={starts}
          showReasons={flaggedOnly}
          onAway={setAway}
          underPlayer={!!onSeek}
        />
      )}
      {onSeek && (
        // Over the end of the list, which keeps room for it below its last passage.
        <div className="pointer-events-none absolute inset-x-0 bottom-3 px-(--scroll-bar)">
          <div className={`${READING} flex flex-col items-center gap-2`}>
            {away && visible.length > 0 && (
              <Button
                size="sm"
                onClick={() => ref.current?.follow()}
                className="pointer-events-auto rounded-full border border-line bg-raised shadow-pop animate-fade-in hover:bg-hover"
              >
                <Arrow aria-hidden /> Back to what is playing
              </Button>
            )}
            <PlayerBar meeting={meeting} onSeek={onSeek} />
          </div>
        </div>
      )}
    </>
  );
}
