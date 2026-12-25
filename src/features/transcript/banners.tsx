import { CancelJob, FixJob, RetryJob } from "@/components/job-actions";
import { JobProgress } from "@/components/job-progress";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { ErrorNote, Note } from "@/components/ui/note";
import { isOpen } from "@/lib/labels";
import { useMeetingJob } from "@/stores/jobs";
import { useSpeakerModelMissing } from "@/stores/models";
import { go } from "@/stores/nav";
import type { Meeting } from "@/types";

/** A new transcription of a meeting that already has a transcript. */
export function JobBanner({ meeting }: { meeting: Meeting }) {
  const job = useMeetingJob(meeting.id);
  return (
    <>
      {job && isOpen(job) && (
        <Card className="mb-3 flex items-center gap-5 px-5 py-4">
          <div className="min-w-0 flex-1">
            <JobProgress job={job} />
            <p className="mt-2 text-caption text-muted">
              The new transcript replaces this one when it finishes. This one stays in Version history.
            </p>
          </div>
          <CancelJob job={job} />
        </Card>
      )}
      {job?.state === "failed" && job.error && (
        <ErrorNote
          error={job.error}
          className="mb-3"
          action={
            <>
              <FixJob job={job} />
              <RetryJob job={job} />
            </>
          }
        />
      )}
    </>
  );
}

/** Conditions that apply while an existing transcript stays readable. */
export function Banners({ meeting }: { meeting: Meeting }) {
  const job = useMeetingJob(meeting.id);
  return (
    <>
      <JobBanner meeting={meeting} />
      {meeting.audioState === "disposal_failed" && (
        <Note tone="warn" className="mb-3">
          Some of this meeting's audio is still on the disk, but nobody can play it. Meeting Desk
          keeps trying to remove it. Check that your storage folder is connected.
        </Note>
      )}
      {meeting.speakerModel === null && meeting.speakerCount === 0 && !(job && isOpen(job)) && (
        <NoSpeakers />
      )}
    </>
  );
}

/** The model may have been installed since this transcript was made. */
function NoSpeakers() {
  const missing = useSpeakerModelMissing();
  if (!missing) {
    return (
      <Note className="mb-3">
        This was transcribed before the model that tells people apart was installed. To see who
        spoke, choose Transcribe Again in the … menu.
      </Note>
    );
  }
  return (
    <Note
      className="mb-3"
      action={
        <Button size="sm" onClick={() => go({ name: "models", show: "speakers" })}>
          Open AI Models
        </Button>
      }
    >
      This doesn't show who spoke, because the model that tells people apart isn't installed.
    </Note>
  );
}
