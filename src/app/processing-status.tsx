import { ChevronRight, Cpu, LoaderCircle } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { Progress } from "@/components/ui/progress";
import { useRail } from "@/features/assistant/use-panel-space";
import { percent, plural } from "@/lib/format";
import { isOpen, isRunning, JOB_LABEL } from "@/lib/labels";
import { useJobs } from "@/stores/jobs";
import { useSpeechModelMissing } from "@/stores/models";
import { type Route, useNav } from "@/stores/nav";

/** Appears only while something is being transcribed or is missing. */
export function ProcessingStatus() {
  const jobs = useJobs((s) => s.jobs);
  const error = useJobs((s) => s.error);
  const missing = useSpeechModelMissing();
  if (missing) return <StatusLink to="models" title="Choose a model" detail="Needed to make transcripts" />;
  // The screen it opens says why, and can try again.
  if (error) return <StatusLink to="queue" title="Progress isn't available" />;
  const open = jobs?.filter(isOpen) ?? [];
  const current = open.find(isRunning);
  if (open.length === 0) return null;
  if (!current) return <StatusLink to="queue" title={`${plural(open.length, "meeting")} waiting`} />;
  const progress = current.progress;
  return (
    <StatusLink to="queue" title={JOB_LABEL[current.state]} detail={progress === null ? undefined : percent(progress)}>
      <Progress label={JOB_LABEL[current.state]} value={progress} />
    </StatusLink>
  );
}

interface StatusLinkProps {
  to: Extract<Route["name"], "models" | "queue">;
  title: string;
  detail?: string;
  children?: React.ReactNode;
}

function StatusLink({ to, title, detail, children }: StatusLinkProps) {
  const go = useNav((s) => s.go);
  const collapsed = useRail();
  if (collapsed) {
    return (
      <IconButton
        label={detail ? `${title}, ${detail}` : title}
        variant="secondary"
        side="right"
        data-nav-item
        onClick={() => go({ name: to })}
        className="mx-auto mb-2 size-9"
      >
        {to === "models" ? <Cpu /> : <LoaderCircle />}
      </IconButton>
    );
  }
  return (
    <button
      type="button"
      data-nav-item
      onClick={() => go({ name: to })}
      className="mb-2.5 w-full shrink-0 rounded-card bg-hover p-3 text-left text-label transition-colors hover:bg-press"
    >
      <span className="flex items-center justify-between gap-2">
        <span className="truncate font-medium">{title}</span>
        <ChevronRight aria-hidden className="size-3.5 shrink-0 text-muted" />
      </span>
      {detail && <span className="mt-0.5 block text-caption text-muted tabular-nums">{detail}</span>}
      {children && <span className="mt-2 block">{children}</span>}
    </button>
  );
}
