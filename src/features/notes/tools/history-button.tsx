import { dateTime } from "@/lib/format";
import { restoreSummary } from "@/stores/summary-text";
import { useSummaryInfo } from "@/stores/text-sources";
import { VersionsButton } from "./versions-button";

/** Earlier summaries of a meeting. */
export function HistoryButton({ meetingId }: { meetingId: string }) {
  const versions = useSummaryInfo((s) => s[meetingId]?.versions);
  if (!versions?.length) return null;
  return (
    <VersionsButton
      label="Earlier summaries"
      versions={versions.map(({ id, atMs, edited, opening }) => ({
        id,
        opening,
        about: `${edited ? "Edited by you" : "As written"}, ${dateTime(atMs)}`,
      }))}
      onRestore={(id) => restoreSummary(meetingId, id)}
    />
  );
}
