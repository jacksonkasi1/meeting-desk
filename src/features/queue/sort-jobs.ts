import { isOpen, isRunning } from "@/lib/labels";
import type { Job } from "@/types";

interface SortedJobs {
  /** Running first, then waiting in the order they will start. */
  open: Job[];
  /** Ended without a transcript, newest first. */
  stopped: Job[];
  done: Job[];
}

export function sortJobs(jobs: Job[]): SortedJobs {
  const ended = jobs.filter((job) => !isOpen(job)).sort((a, b) => b.createdAtMs - a.createdAtMs);
  return {
    open: jobs
      .filter(isOpen)
      .sort((a, b) => Number(isRunning(b)) - Number(isRunning(a)) || a.createdAtMs - b.createdAtMs),
    stopped: ended.filter((job) => job.state !== "completed"),
    done: ended.filter((job) => job.state === "completed"),
  };
}
