import { Filter } from "lucide-react";
import type { ComponentProps } from "react";
import { EmptyState } from "@/components/empty-state";
import { READING } from "@/components/page";
import { Button } from "@/components/ui/button";
import type { Meeting } from "@/types";
import { Banners } from "./banners";
import { SegmentList } from "./segment-list";
import { SpeakerStrip } from "./speaker-strip";
import type { SegmentFilter } from "./use-segments";

interface TranscriptPanelProps
  extends Omit<ComponentProps<typeof SegmentList>, "segments" | "starts" | "showReasons"> {
  meeting: Meeting;
  filter: SegmentFilter;
}

/** Who spoke, and what they said. */
export function TranscriptPanel({ meeting, filter, ...list }: TranscriptPanelProps) {
  const { visible, starts, flaggedOnly, flaggedCount } = filter;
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
        <SegmentList {...list} segments={visible} starts={starts} showReasons={flaggedOnly} />
      )}
    </>
  );
}
