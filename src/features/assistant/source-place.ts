import { clock } from "@/lib/format";
import type { AssistantSource, MeetingPart } from "@/types";

export const PART_NAME: Record<MeetingPart, string> = {
  summary: "Summary",
  transcript: "Transcript",
  notes: "My thoughts",
};

/** "Priya Raman, 4:12", or the part of the meeting. */
export function sourcePlace({ speaker, startMs, part }: AssistantSource): string {
  const said = [speaker, startMs === null ? null : clock(startMs)].filter(Boolean).join(", ");
  return said || PART_NAME[part];
}
