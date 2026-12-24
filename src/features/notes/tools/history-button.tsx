import { dateTime } from "@/lib/format";
import { api } from "@/services/api";
import { restoreSummary } from "@/stores/summary-text";
import { useSummaryInfo } from "@/stores/text-sources";
import { summaryKey } from "@/stores/texts";
import { VersionsButton } from "./versions-button";

/** Earlier summaries of a meeting. */
export function HistoryButton({ meetingId }: { meetingId: string }) {
  const versions = useSummaryInfo((s) => s[meetingId]?.versions);
  if (!versions?.length) return null;
  return (
    <VersionsButton
      textKey={summaryKey(meetingId)}
      label="Earlier summaries"
      versions={versions.map(({ id, atMs, edited, opening }) => ({
        id,
        opening,
        about: edited ? "Edited by you" : "As written",
        date: dateTime(atMs),
      }))}
      onRead={(id) => api.getSummaryVersion(meetingId, id)}
      onRestore={(id) => restoreSummary(meetingId, id)}
    />
  );
}
