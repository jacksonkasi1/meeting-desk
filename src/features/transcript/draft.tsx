import { type RefObject, useLayoutEffect, useRef } from "react";
import { CancelJob } from "@/components/job-actions";
import { JobProgress } from "@/components/job-progress";
import { Card } from "@/components/ui/card";
import { LiveLines } from "@/features/live/live-lines";
import { useLiveTranscript } from "@/hooks/use-live-transcript";
import { isOpen } from "@/lib/labels";
import { useMeetingJob } from "@/stores/jobs";
import { useSpeakerModelMissing } from "@/stores/models";
import type { Meeting } from "@/types";
import { NoTranscript } from "./no-transcript";
import { returnTo, type TalkPlace } from "./talk-place";

interface DraftProps {
  meeting: Meeting;
  /** Where these words were being read. */
  place: RefObject<TalkPlace | null>;
}

/** The words shown during the recording, until the final transcript is saved. */
export function Draft({ meeting, place }: DraftProps) {
  const root = useRef<HTMLDivElement>(null);
  const live = useLiveTranscript(meeting.id);
  const job = useMeetingJob(meeting.id);
  const speakersFollow = !useSpeakerModelMissing();
  const written = !!live?.lines.length;
  useLayoutEffect(() => {
    const scroller = root.current?.closest<HTMLElement>("[role=tabpanel]");
    if (written && scroller && place.current) returnTo(scroller, place.current);
  }, [written, place]);
  if (live === undefined) return null;
  if (!live?.lines.length) return <NoTranscript meeting={meeting} />;
  return (
    <div ref={root} className="pb-20">
      <Card className="mb-3 px-5 py-4">
        <div className="flex min-h-8 items-center justify-between gap-5">
          <p role="status">{speakersFollow
              ? "Draft. The final version with speakers is on its way."
              : "Draft. The final version is on its way."}</p>
          {job && isOpen(job) && <CancelJob job={job} />}
        </div>
        {job && isOpen(job) && (
          <div className="mt-2">
            <JobProgress job={job} />
          </div>
        )}
      </Card>
      <LiveLines lines={live.lines} />
    </div>
  );
}
