import { StageProgress } from "@/components/stage-progress";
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
    <StageProgress
      label={JOB_LABEL[job.state]}
      value={job.progress}
      facts={facts.join(" · ")}
      waiting={!isRunning(job)}
    />
  );
}
