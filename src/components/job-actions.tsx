import { Button } from "@/components/ui/button";
import { useAction } from "@/hooks/use-action";
import { api } from "@/services/api";
import { go } from "@/stores/nav";
import type { AppError, ErrorCode, Job } from "@/types";

export function CancelJob({ job }: { job: Job }) {
  const { busy, run } = useAction();
  return (
    <Button size="sm" disabled={busy} onClick={() => void run(() => api.cancelJob(job.id))}>
      Cancel
    </Button>
  );
}

export function RetryJob({ job, primary }: { job: Job; primary?: boolean }) {
  const { busy, run } = useAction();
  if (!job.canRetry) return null;
  return (
    <Button
      size={primary ? "md" : "sm"}
      variant={primary ? "primary" : "secondary"}
      disabled={busy}
      onClick={() => void run(() => api.retryJob(job.id))}
    >
      Try again
    </Button>
  );
}

const MODEL_ERRORS: ErrorCode[] = ["model_missing", "model_corrupted", "model_incompatible"];
const SETTINGS_ERRORS: ErrorCode[] = ["storage_unavailable", "disk_full"];

interface FixErrorProps {
  error: AppError | null;
  /** The models to show, if one of them is the problem. */
  models?: "summaries";
}

/** A shortcut to the screen where a problem can be fixed. */
export function FixError({ error, models }: FixErrorProps) {
  const code = error?.code;
  if (code && MODEL_ERRORS.includes(code)) {
    return (
      <Button size="sm" onClick={() => go({ name: "models", show: models })}>
        Open AI Models
      </Button>
    );
  }
  if (code && SETTINGS_ERRORS.includes(code)) {
    return (
      <Button size="sm" onClick={() => go({ name: "settings", tab: "storage" })}>
        Open Storage
      </Button>
    );
  }
  return null;
}

export const FixJob = ({ job }: { job: Job }) => <FixError error={job.error} />;
