import { LoaderCircle, NotebookPen, TriangleAlert } from "lucide-react";
import { EmptyState } from "@/components/empty-state";
import { FixError } from "@/components/job-actions";
import { errorText } from "@/lib/error-text";
import { useSummaryModelMissing } from "@/stores/models";
import { useSettings } from "@/stores/settings";
import type { SummaryState } from "@/types";
import { CancelSummary, ChooseSummaryModel, SummariseButton } from "./summary-buttons";
import { isWorking, SummaryProgress } from "./summary-progress";

/** What to show, and what can be done, while a meeting has no summary. */
export function NoSummary({ meetingId, state }: { meetingId: string; state: SummaryState }) {
  const missing = useSummaryModelMissing();
  const online = useSettings((s) => s.settings?.online.summaries ?? false);
  if (isWorking(state)) {
    const waiting = state.kind === "waiting";
    return (
      <EmptyState
        icon={LoaderCircle}
        title={waiting ? "Waiting to summarise" : online ? "Summarising online" : "Summarising on this Mac"}
        actions={<CancelSummary meetingId={meetingId} />}
      >
        <p>
          {waiting
            ? "It starts when the work before it is done."
            : "You can leave this screen. It keeps working."}
        </p>
        {!waiting && (
          <div className="mt-6 text-left text-ink">
            <SummaryProgress state={state} />
          </div>
        )}
      </EmptyState>
    );
  }
  if (missing) {
    return (
      <EmptyState
        icon={NotebookPen}
        title="Choose a model for summaries"
        actions={<ChooseSummaryModel variant="primary" />}
      >
        It writes the main points, decisions and to-dos of a meeting.
      </EmptyState>
    );
  }
  if (state.kind === "failed") {
    return (
      <EmptyState
        icon={TriangleAlert}
        title="The summary wasn't written"
        actions={
          <>
            <FixError error={state.error} models="summaries" />
            <SummariseButton meetingId={meetingId} variant="primary">
              Try again
            </SummariseButton>
          </>
        }
      >
        <p role="alert">{errorText(state.error)}</p>
      </EmptyState>
    );
  }
  return (
    <EmptyState
      icon={NotebookPen}
      title="No summary yet"
      actions={
        <SummariseButton meetingId={meetingId} variant="primary">
          Summarise
        </SummariseButton>
      }
    >
      Get the main points, decisions and to-dos on one page.
    </EmptyState>
  );
}
