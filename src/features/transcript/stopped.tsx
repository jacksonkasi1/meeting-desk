import { Ban, CircleDashed, TriangleAlert } from "lucide-react";
import { EmptyState } from "@/components/empty-state";
import { FixJob, RetryJob } from "@/components/job-actions";
import type { Job, Meeting } from "@/types";
import { errorText } from "@/lib/error-text";
import { DeleteButton, TranscribeButton } from "./meeting-buttons";

const STOPPED = {
  failed: {
    icon: TriangleAlert,
    title: "Transcription failed",
    text: "Something went wrong while transcribing this meeting.",
  },
  cancelled: {
    icon: Ban,
    title: "Transcription was cancelled",
    text: "You can start it again whenever you like.",
  },
  interrupted: {
    icon: CircleDashed,
    title: "This meeting was interrupted",
    text: "Meeting Desk closed before it finished, but the audio up to then is saved.",
  },
};

/** Why there is no transcript, and the way to get one. */
export function Stopped({ meeting, job }: { meeting: Meeting; job: Job | null }) {
  if (!job && meeting.durationMs === 0) {
    return (
      <EmptyState
        icon={TriangleAlert}
        title="No audio was captured"
        actions={<DeleteButton meeting={meeting} />}
      >
        Check your microphone before you record again.
      </EmptyState>
    );
  }
  const { icon, title, text } = STOPPED[meeting.status as keyof typeof STOPPED];
  const available = meeting.audioState === "available";
  return (
    <EmptyState
      icon={icon}
      title={title}
      actions={
        <>
          {job && <FixJob job={job} />}
          {job && <RetryJob job={job} primary />}
          {!job && available && <TranscribeButton meeting={meeting} label="Transcribe" />}
        </>
      }
    >
      {job?.error ? errorText(job.error) : text}
      {!available && " The audio is no longer available, so it can't be transcribed again."}
    </EmptyState>
  );
}
