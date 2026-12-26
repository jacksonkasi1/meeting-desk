import { CancelJob, FixJob, RetryJob } from "@/components/job-actions";
import { JobProgress } from "@/components/job-progress";
import { Button } from "@/components/ui/button";
import { Row } from "@/components/ui/rows";
import { duration } from "@/lib/format";
import { isOpen, isRunning, JOB_LABEL, jobLabel } from "@/lib/labels";
import { go } from "@/stores/nav";
import type { Job } from "@/types";

export function JobRow({ job }: { job: Job }) {
  const open = () => go({ name: "transcript", id: job.meetingId });
  return (
    <li>
      <Row
        title={
          <button
            type="button"
            data-nav-item
            onClick={open}
            className="block max-w-full truncate rounded-control text-left font-medium hover:underline"
          >
            {job.meetingTitle}
          </button>
        }
        description={isRunning(job) ? undefined : <Outcome job={job} />}
        below={isRunning(job) && <JobProgress job={job} />}
      >
        {isOpen(job) && <CancelJob job={job} />}
        {!isOpen(job) && <FixJob job={job} />}
        {!isOpen(job) && <RetryJob job={job} />}
        {job.state === "completed" && (
          <Button size="sm" onClick={open}>
            Open
          </Button>
        )}
      </Row>
    </li>
  );
}

function Outcome({ job }: { job: Job }) {
  if (job.state === "completed") return `Transcribed in ${duration(job.elapsedMs)}`;
  if (!job.error || isOpen(job)) return jobLabel(job);
  return (
    <>
      <span className="text-warn-text">{JOB_LABEL[job.state]}.</span> {job.error.message}{" "}
      {job.error.action}
    </>
  );
}
