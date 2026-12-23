import { Button } from "@/components/ui/button";
import type { Speaker } from "@/types";
import { Chip } from "./chip";
import { SpeakerDot, UNKNOWN, UNKNOWN_LABEL } from "./speakers";
import type { SegmentFilter } from "./use-segments";

interface SpeakerStripProps {
  speakers: Speaker[];
  filter: SegmentFilter;
}

/** Chooses whose words to show. Pointless while only one person spoke. */
export function SpeakerStrip({ speakers, filter }: SpeakerStripProps) {
  const { unknownCount } = filter;
  if (speakers.length + (unknownCount > 0 ? 1 : 0) < 2) return null;
  return (
    <div
      role="group"
      aria-label="Filter by speaker"
      className="-mx-0.5 flex max-h-19 flex-wrap items-center gap-1.5 overflow-y-auto p-0.5"
    >
      {speakers.map((speaker) => (
        <Chip
          key={speaker.id}
          pressed={filter.speakers.has(speaker.id)}
          onClick={() => filter.toggleSpeaker(speaker.id)}
        >
          <SpeakerDot speaker={speaker} />
          <span className="max-w-40 truncate">{speaker.name}</span>
        </Chip>
      ))}
      {unknownCount > 0 && (
        <Chip pressed={filter.speakers.has(UNKNOWN)} onClick={() => filter.toggleSpeaker(UNKNOWN)}>
          <SpeakerDot speaker={null} />
          {UNKNOWN_LABEL}
        </Chip>
      )}
      {filter.speakers.size > 0 && (
        <Button variant="link" size="sm" onClick={filter.reset} className="h-8 px-1.5">
          Show all
        </Button>
      )}
    </div>
  );
}
