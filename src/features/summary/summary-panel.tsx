import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import type { Resource } from "@/hooks/use-resource";
import { useSummaryModelMissing } from "@/stores/models";
import type { MeetingSummary } from "@/types";
import { NoSummary } from "./no-summary";
import { SummariseButton } from "./summary-buttons";
import { SummaryStatus } from "./summary-status";
import { SummaryText } from "./summary-text";

interface SummaryPanelProps {
  meetingId: string;
  resource: Resource<MeetingSummary>;
}

export function SummaryPanel({ meetingId, resource: { data, error, reload } }: SummaryPanelProps) {
  const missing = useSummaryModelMissing();
  if (error) {
    return <ErrorNote error={error} action={<Button size="sm" onClick={reload}>Try again</Button>} />;
  }
  if (!data) return null;
  const { state, summary } = data;
  if (!summary) return <NoSummary meetingId={meetingId} state={state} />;
  const { outdated } = summary;
  const canRepeat = state.kind === "idle" && !outdated && !missing;
  return (
    <>
      <SummaryStatus meetingId={meetingId} state={state} outdated={outdated} />
      <SummaryText
        summary={summary}
        action={
          canRepeat && (
            <SummariseButton meetingId={meetingId} variant="ghost" size="sm">
              Summarise again
            </SummariseButton>
          )
        }
      />
    </>
  );
}
