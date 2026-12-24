import { Button } from "@/components/ui/button";
import { useAction } from "@/hooks/use-action";
import { api } from "@/services/api";
import { useSummaryModelMissing } from "@/stores/models";
import { ChooseSummaryModel } from "./summary-buttons";
import type { useBacklog } from "./use-backlog";

/** Starts summarising the meetings that never were, or stops it. */
export function BacklogButton({ backlog }: { backlog: ReturnType<typeof useBacklog> }) {
  const noModel = useSummaryModelMissing();
  const { busy, run } = useAction();
  const { data, reload } = backlog;
  const act = (command: () => Promise<unknown>) => () => void run(command).then(reload);
  if (!data) return null;
  if (data.waiting > 0) {
    return (
      <Button size="sm" aria-label="Stop summarising" disabled={busy} onClick={act(api.cancelSummarizeAll)}>
        Stop
      </Button>
    );
  }
  if (noModel) return <ChooseSummaryModel size="sm" />;
  return (
    <Button size="sm" disabled={busy} onClick={act(api.summarizeAll)}>
      {data.missing === 1 ? "Summarise" : "Summarise all"}
    </Button>
  );
}
