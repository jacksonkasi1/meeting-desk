import { AudioLines } from "lucide-react";
import { EmptyState } from "@/components/empty-state";
import { COLUMN } from "@/components/page";
import { LiveLines } from "@/features/live/live-lines";
import { VersionPreview } from "@/features/transcript/version-preview";
import { PANEL } from "@/features/transcript/workspace-frame";
import { useLiveTranscript } from "@/hooks/use-live-transcript";
import type { Transcript } from "@/types";
import { OpenInApp } from "./open-in-app";

const waits = (transcript: Transcript | null) =>
  !transcript || transcript.meeting.status === "queued" || transcript.meeting.status === "processing";

/** The final transcript to read, and until then the words heard while recording. */
export function RecordedWords({ meetingId, transcript }: { meetingId: string; transcript: Transcript | null }) {
  const live = useLiveTranscript(meetingId);
  if (transcript?.segments.length) {
    return (
      <div className={PANEL}>
        <div className={`${COLUMN} space-y-4 pt-4 pb-6`}>
          <VersionPreview version={transcript} compared={null} otherIs="before" />
          <OpenInApp meetingId={meetingId} part="transcript" />
        </div>
      </div>
    );
  }
  if (!transcript && live === undefined) return null;
  if (live?.lines.length) {
    return (
      <div className={PANEL}>
        <div className={`${COLUMN} pt-3 pb-6`}>
          <p role="status" className="pb-3 text-caption text-muted">
            {waits(transcript) ? "Draft. The final version is on its way." : "Draft. The final version was not written."}
          </p>
          <LiveLines lines={live.lines} />
        </div>
      </div>
    );
  }
  return (
    <EmptyState
      icon={AudioLines}
      title={waits(transcript) ? "Your transcript is on its way" : "There is no transcript"}
      actions={<OpenInApp meetingId={meetingId} part="transcript" />}
    />
  );
}
