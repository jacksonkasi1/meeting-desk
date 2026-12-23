import { clock } from "@/lib/format";
import type { Transcript } from "@/types";
import { UNKNOWN_LABEL } from "./speakers";

/** Formats the full transcript cleanly with timestamps and speaker names. */
export function formatTranscript(transcript: Transcript): string {
  const names = new Map(transcript.speakers.map((s) => [s.id, s.name]));
  const hasSpeakers = transcript.speakers.length > 0;
  return transcript.segments
    .map((segment) => {
      const time = clock(segment.startMs);
      const name = hasSpeakers
        ? (segment.speakerId ? names.get(segment.speakerId) : undefined) ?? UNKNOWN_LABEL
        : null;
      return name ? `[${time}] ${name}: ${segment.text}` : `[${time}] ${segment.text}`;
    })
    .join("\n\n");
}
