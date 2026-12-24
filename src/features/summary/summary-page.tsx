import { useEffect } from "react";
import { TextPage } from "@/features/notes/text-page";
import { dateTime } from "@/lib/format";
import { on } from "@/services/api";
import { refreshSummaries } from "@/stores/summary-text";
import { useSummaryInfo } from "@/stores/text-sources";
import { summaryKey } from "@/stores/texts";
import type { Summary } from "@/types";
import { SummariseAgain } from "./summary-buttons";

interface SummaryPageProps {
  meetingId: string;
  summary: Summary;
  canRepeat: boolean;
}

/** The summary as a note that a person can write in. */
export function SummaryPage({ meetingId, summary, canRepeat }: SummaryPageProps) {
  useEffect(() => {
    void refreshSummaries();
    return on("summaries-changed", () => void refreshSummaries());
  }, [meetingId]);
  return (
    <article aria-label="Summary" className="flex flex-1 flex-col">
      <TextPage textKey={summaryKey(meetingId)} className="max-w-2xl flex-1 pb-6">
        <MadeBy meetingId={meetingId} summary={summary} canRepeat={canRepeat} />
      </TextPage>
    </article>
  );
}

function MadeBy({ meetingId, summary, canRepeat }: SummaryPageProps) {
  const edited = useSummaryInfo((s) => s[meetingId]?.edited ?? false);
  const { overview, keyPoints, decisions, actions, atMs, model } = summary;
  const empty = !overview.trim() && keyPoints.length + decisions.length + actions.length === 0;
  const written = `ritten ${model.name ? `by ${model.name} ` : ""}on ${dateTime(atMs)}`;
  return (
    <footer className="mt-4 flex min-h-8 items-center justify-between gap-4 text-caption text-muted">
      <p>
        {empty && !edited && "Too little was said to summarise. "}
        {edited ? `Edited by you. First w${written}.` : `W${written}. It can contain mistakes, so check what matters.`}
      </p>
      {canRepeat && <SummariseAgain meetingId={meetingId} edited={edited} />}
    </footer>
  );
}
