import { FixError } from "@/components/job-actions";
import { Card } from "@/components/ui/card";
import { ErrorNote, Note } from "@/components/ui/note";
import { useSummaryModelMissing } from "@/stores/models";
import type { SummaryState } from "@/types";
import { CancelSummary, ChooseSummaryModel, SummariseButton } from "./summary-buttons";
import { isWorking, SummaryProgress } from "./summary-progress";

interface SummaryStatusProps {
  meetingId: string;
  state: SummaryState;
  outdated: boolean;
}

/** What applies to a summary that stays readable meanwhile. */
export function SummaryStatus({ meetingId, state, outdated }: SummaryStatusProps) {
  const missing = useSummaryModelMissing();
  if (isWorking(state)) {
    return (
      <Card className="mb-6 flex items-center gap-5 px-5 py-4">
        <div className="min-w-0 flex-1">
          <SummaryProgress state={state} />
          <p className="mt-2 text-caption text-muted">The new summary replaces this one when it is ready. This one can be brought back.</p>
        </div>
        <CancelSummary meetingId={meetingId} />
      </Card>
    );
  }
  if (state.kind === "failed") {
    return (
      <ErrorNote
        error={state.error}
        className="mb-6"
        action={
          <>
            <FixError error={state.error} models="summaries" />
            <SummariseButton meetingId={meetingId} size="sm">
              Try again
            </SummariseButton>
          </>
        }
      />
    );
  }
  if (!outdated) return null;
  return (
    <Note
      className="mb-6"
      action={
        missing ? (
          <ChooseSummaryModel size="sm" />
        ) : (
          <SummariseButton meetingId={meetingId} size="sm">
            Update
          </SummariseButton>
        )
      }
    >
      The transcript has changed since.
      {missing && " To update the summary, choose a model for summaries."}
    </Note>
  );
}
