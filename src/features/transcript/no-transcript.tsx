import { FileQuestion, KeyRound, LoaderCircle, Mic } from "lucide-react";
import { EmptyState } from "@/components/empty-state";
import { CancelJob } from "@/components/job-actions";
import { JobProgress } from "@/components/job-progress";
import { Button } from "@/components/ui/button";
import { isOpen, WAIT_LABEL, WAIT_NOTE } from "@/lib/labels";
import { useMeetingJob } from "@/stores/jobs";
import { go } from "@/stores/nav";
import { useTranscriptService } from "@/stores/online";
import type { Job, Meeting } from "@/types";
import { DeleteButton, TranscribeButton } from "./meeting-buttons";
import { Stopped } from "./stopped";

/** What to show, and what can be done, while a meeting has no transcript. */
export function NoTranscript({ meeting }: { meeting: Meeting }) {
  const job = useMeetingJob(meeting.id);
  if (meeting.status === "recording") {
    return (
      <EmptyState
        icon={Mic}
        title="This meeting is still recording"
        actions={<Button onClick={() => go({ name: "recording" })}>Go to Recording</Button>}
      />
    );
  }
  if (job && isOpen(job)) return <Processing job={job} />;
  if (meeting.status === "queued" || meeting.status === "processing") {
    return <EmptyState icon={LoaderCircle} title="Waiting to transcribe" />;
  }
  if (meeting.audioState === "key_lost") {
    return (
      <EmptyState
        icon={KeyRound}
        title="This recording can't be recovered"
        actions={<DeleteButton meeting={meeting} />}
      >
        Its audio could be opened only until Meeting Desk closed.
      </EmptyState>
    );
  }
  if (["failed", "cancelled", "interrupted"].includes(meeting.status)) {
    return <Stopped meeting={meeting} job={job} />;
  }
  const available = meeting.audioState === "available";
  return (
    <EmptyState
      icon={FileQuestion}
      title="No speech found"
      actions={
        available ? (
          <TranscribeButton meeting={meeting} label="Try again" />
        ) : (
          <DeleteButton meeting={meeting} />
        )
      }
    >
      {available
        ? "Check that the right microphone was used, or choose another model and try again."
        : "Check that the right microphone was used before you record again."}
    </EmptyState>
  );
}

function Processing({ job }: { job: Job }) {
  const service = useTranscriptService();
  const waiting = job.state === "queued";
  // Not its turn in the queue, but something that keeps every meeting waiting.
  const why = waiting ? job.waitsFor : null;
  const running = service ? `Transcribing with ${service}` : "Transcribing on this Mac";
  return (
    <EmptyState
      icon={LoaderCircle}
      title={why ? WAIT_LABEL[why] : waiting ? "Waiting to transcribe" : running}
      actions={<CancelJob job={job} />}
    >
      <p>
        {why
          ? WAIT_NOTE[why]
          : waiting
            ? "This meeting starts when the ones before it finish."
            : "You can leave this screen. It keeps working."}
      </p>
      {!waiting && (
        <div className="mt-6 text-left text-ink">
          <JobProgress job={job} />
        </div>
      )}
    </EmptyState>
  );
}
