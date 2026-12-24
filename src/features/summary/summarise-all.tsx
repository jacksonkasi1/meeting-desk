import { LoaderCircle, NotebookPen, X } from "lucide-react";
import { Card } from "@/components/ui/card";
import { IconButton } from "@/components/ui/icon-button";
import { useHiddenBacklog } from "@/stores/backlog";
import { useRecording } from "@/stores/recording";
import { BacklogButton } from "./backlog-button";
import { backlogText, useBacklog } from "./use-backlog";

/** Offers to summarise the meetings that never were, and shows how it goes. */
export function SummariseAll() {
  const backlog = useBacklog();
  const { hidden, hide } = useHiddenBacklog();
  const recording = useRecording((s) => s.status !== null);
  const { data } = backlog;
  const working = data !== null && data.waiting > 0;
  if (!data || (!working && (hidden || data.missing === 0))) return null;
  return (
    <Card className="mb-4 flex items-center gap-3 py-2 pr-2 pl-3 text-label">
      <span aria-hidden className="shrink-0 text-muted [&_svg]:size-4">
        {working && !recording ? (
          <LoaderCircle className="animate-spin [animation-duration:2s]" />
        ) : (
          <NotebookPen />
        )}
      </span>
      <p role="status" className="min-w-0 flex-1 tabular-nums">
        {backlogText(data, recording)}
      </p>
      <div className="flex shrink-0 items-center gap-1">
        <BacklogButton backlog={backlog} />
        {!working && (
          <IconButton label="Hide" onClick={hide}>
            <X />
          </IconButton>
        )}
      </div>
    </Card>
  );
}
