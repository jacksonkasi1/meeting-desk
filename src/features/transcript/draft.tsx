import { type RefObject, useLayoutEffect, useRef } from "react";
import { LiveLines } from "@/features/live/live-lines";
import { useLiveTranscript } from "@/hooks/use-live-transcript";
import { useMeetingJob } from "@/stores/jobs";
import type { Meeting } from "@/types";
import { DraftStatus } from "./draft-status";
import { NoTranscript } from "./no-transcript";
import { returnTo, type TalkPlace } from "./talk-place";

interface DraftProps {
  meeting: Meeting;
  /** Where these words were being read. */
  place: RefObject<TalkPlace | null>;
}

/**
 * The words heard during the recording, for as long as the meeting has no
 * transcript: while it waits or is transcribed, and when that was given up.
 * Without such words, what can be done instead.
 */
export function Draft({ meeting, place }: DraftProps) {
  const root = useRef<HTMLDivElement>(null);
  const live = useLiveTranscript(meeting.id);
  const job = useMeetingJob(meeting.id);
  const written = !!live?.lines.length;
  useLayoutEffect(() => {
    const scroller = root.current?.closest<HTMLElement>("[role=tabpanel]");
    if (written && scroller && place.current) returnTo(scroller, place.current);
  }, [written, place]);
  if (live === undefined) return null;
  if (!live?.lines.length || meeting.status === "recording") return <NoTranscript meeting={meeting} />;
  return (
    <div ref={root} className="pb-20">
      <DraftStatus meeting={meeting} job={job} />
      <LiveLines lines={live.lines} />
    </div>
  );
}
