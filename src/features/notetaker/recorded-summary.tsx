import { NotebookPen, TriangleAlert } from "lucide-react";
import { lazy, Suspense, useCallback } from "react";
import { EmptyState } from "@/components/empty-state";
import { COLUMN } from "@/components/page";
import { isWorking, SummaryProgress } from "@/features/summary/summary-progress";
import { useResource } from "@/hooks/use-resource";
import { api } from "@/services/api";
import { summaryKey } from "@/stores/texts";
import type { MeetingSummary, Transcript } from "@/types";
import { OpenInApp } from "./open-in-app";

const ReadOnlyText = lazy(() => import("@/features/notes/read-only-text"));

interface RecordedSummaryProps {
  meetingId: string;
  transcript: Transcript | null;
  summary: MeetingSummary | null;
}

/** The summary to read. It is written and changed in the main window. */
export function RecordedSummary({ meetingId, transcript, summary }: RecordedSummaryProps) {
  if (!summary) return null;
  if (summary.summary) return <Written meetingId={meetingId} />;
  const { state } = summary;
  const open = <OpenInApp meetingId={meetingId} part="summary" />;
  if (isWorking(state)) {
    return (
      <div className={`${COLUMN} pt-6`}>
        <SummaryProgress state={state} />
      </div>
    );
  }
  if (state.kind === "failed") {
    return <EmptyState icon={TriangleAlert} title="The summary wasn't written" actions={open} />;
  }
  return transcript?.segments.length ? (
    <EmptyState icon={NotebookPen} title="No summary yet" actions={open} />
  ) : (
    <EmptyState icon={NotebookPen} title="Your summary is written once the transcript is ready" />
  );
}

function Written({ meetingId }: { meetingId: string }) {
  const load = useCallback(() => api.getSummaryDocument(meetingId), [meetingId]);
  const { data } = useResource(load, "summaries-changed");
  if (!data) return null;
  return (
    <div className={`${COLUMN} space-y-4 pt-4 pb-6`}>
      <Suspense>
        <ReadOnlyText textKey={summaryKey(meetingId)} doc={data.doc} />
      </Suspense>
      <OpenInApp meetingId={meetingId} part="summary" />
    </div>
  );
}
