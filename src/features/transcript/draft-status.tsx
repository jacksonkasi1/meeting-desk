import { CancelJob, FixJob, RetryJob } from "@/components/job-actions";
import { errorText } from "@/lib/error-text";
import { percent } from "@/lib/format";
import { isOpen, isRunning, JOB_LABEL, jobLabel } from "@/lib/labels";
import { useSpeakerModelMissing } from "@/stores/models";
import type { Job, Meeting } from "@/types";
import { TranscribeButton } from "./meeting-buttons";

const STOPPED: Partial<Record<Meeting["status"], string>> = {
  failed: "The final version could not be written.",
  cancelled: "The final version was cancelled.",
  interrupted: "The final version was interrupted.",
};

/** What a job is doing, in a few words. */
function stage(job: Job): string {
  const done = isRunning(job) && job.progress !== null ? ` · ${percent(job.progress)}` : "";
  return `${jobLabel(job)}${done}`;
}

/** One quiet line above the words heard while recording: what becomes of them. */
export function DraftStatus({ meeting, job }: { meeting: Meeting; job: Job | null }) {
  const speakersFollow = !useSpeakerModelMissing();
  const pending = meeting.status === "queued" || meeting.status === "processing";
  const open = job && isOpen(job) ? job : null;
  if (pending || open) {
    return (
      <div className="mb-3 flex min-h-8 flex-wrap items-center justify-between gap-x-5 gap-y-1 text-caption text-muted">
        <p role="status">
          {speakersFollow
            ? "Draft. The final version with speakers is on its way."
            : "Draft. The final version is on its way."}
        </p>
        <div className="flex items-center gap-3">
          <span className="tabular-nums">{open ? stage(open) : JOB_LABEL.queued}</span>
          {open && <CancelJob job={open} />}
        </div>
      </div>
    );
  }
  const available = meeting.audioState === "available";
  return (
    <div className="mb-3 text-caption text-muted">
      <div className="flex min-h-8 flex-wrap items-center justify-between gap-x-5 gap-y-1">
        <p role="status">
          Draft, as heard while recording. {STOPPED[meeting.status] ?? "The final version found no words."}
        </p>
        <div className="flex items-center gap-3">
          {job && <FixJob job={job} />}
          {job && <RetryJob job={job} />}
          {!job?.canRetry && available && <TranscribeButton meeting={meeting} label="Try again" />}
        </div>
      </div>
      {job?.error && <p>{errorText(job.error)}</p>}
      {!available && <p>The audio is no longer available, so it can't be transcribed again.</p>}
    </div>
  );
}
