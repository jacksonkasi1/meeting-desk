import { Progress } from "@/components/ui/progress";
import { duration, percent } from "@/lib/format";
import { isRunning, JOB_LABEL } from "@/lib/labels";
import type { Job } from "@/types";

/** The current stage with its measured progress, or a moving bar without one. */
export function JobProgress({ job }: { job: Job }) {
  const facts = [
    job.progress !== null && percent(job.progress),
    job.remainingMs !== null && `about ${duration(job.remainingMs)} left`,
  ].filter(Boolean);
  return (
    <div>
      <div className="mb-2 flex justify-between gap-4 text-label">
        <span>{JOB_LABEL[job.state]}</span>
        <span className="text-muted tabular-nums">{facts.join(" · ")}</span>
      </div>
      {isRunning(job) && <Progress label={JOB_LABEL[job.state]} value={job.progress} />}
    </div>
  );
}
