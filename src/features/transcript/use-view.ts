import { useState } from "react";
import type { MeetingSummary, Transcript } from "@/types";

export type MeetingView = "summary" | "transcript" | "notes";

export const VIEWS: { id: MeetingView; label: string }[] = [
  { id: "summary", label: "Summary" },
  { id: "transcript", label: "Transcript" },
  { id: "notes", label: "My notes" },
];

/** As the search of all meetings compares: without case and accents. */
const plain = (text: string) => text.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase();

function firstView(transcript: Transcript, summary: MeetingSummary | null, find?: string): MeetingView {
  const wanted = plain(find?.trim() ?? "");
  // What was found and is not in the transcript is in the notes.
  if (wanted && !transcript.segments.some(({ text }) => plain(text).includes(wanted))) return "notes";
  return transcript.segments.length > 0 && summary?.summary ? "summary" : "transcript";
}

/**
 * Which side of a meeting shows. It is chosen once, when the meeting opens;
 * after that only a person changes it. Null until `ready`.
 */
export function useView(
  ready: boolean,
  transcript: Transcript | null,
  summary: MeetingSummary | null,
  find?: string,
) {
  const [view, setView] = useState<MeetingView | null>(null);
  if (view === null && ready && transcript) setView(firstView(transcript, summary, find));
  return [view, setView] as const;
}
