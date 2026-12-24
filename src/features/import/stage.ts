import { percent } from "@/lib/format";
import { isRunning, JOB_LABEL } from "@/lib/labels";
import { type ImportFile, isHeld } from "@/stores/imports";
import type { Job, JobState } from "@/types";

/** How much of the work is over when a step begins, and how much the step is. */
const STEPS: Partial<Record<JobState, [number, number]>> = {
  preparing: [0, 0.1],
  transcribing: [0.1, 0.7],
  identifying_speakers: [0.8, 0.1],
  aligning: [0.9, 0.05],
};
const TRANSCRIBED = 0.95;

export interface Stage {
  /** 0 to 1. */
  done: number;
  label: string;
  busy: boolean;
  /** Not begun, so it can still be removed. */
  held: boolean;
}

/** Where a file is, in a few words. */
export function stageOf(file: ImportFile, job: Job | undefined, stopped: boolean): Stage {
  const stage = (done: number, label: string, busy: boolean): Stage => ({
    done,
    label,
    busy,
    held: isHeld(file, job),
  });
  if (file.state === "done") return stage(1, "Done", false);
  if (file.state === "adding") return stage(0, "Adding", true);
  if (file.summary === "writing") return stage(TRANSCRIBED, "Writing summary", true);
  if (file.summary) return stage(TRANSCRIBED, "Waiting for summary", false);
  if (file.state === "added" && job && isRunning(job)) {
    const [from, size] = STEPS[job.state] ?? [0, 0];
    const amount = job.progress === null ? "" : ` ${percent(job.progress)}`;
    return stage(from + size * (job.progress ?? 0), JOB_LABEL[job.state] + amount, true);
  }
  const added = file.state === "added" || (file.state === "waiting" && !stopped);
  return stage(0, added ? "Waiting" : "Not added", false);
}
