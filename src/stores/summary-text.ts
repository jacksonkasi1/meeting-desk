import { coalesce } from "@/lib/coalesce";
import { toBlocks } from "@/lib/note-blocks";
import { api } from "@/services/api";
import { draftOf, replaceDraft, saveNotes, whenSaved } from "@/stores/notes";
import { forgetInfo, infoOf, keepInfo, useSummaryInfo } from "@/stores/text-sources";
import { summaryKey } from "@/stores/texts";
import { notify } from "@/stores/toasts";
import type { SummaryDocument } from "@/types";

function show(summary: SummaryDocument): void {
  keepInfo(summary);
  replaceDraft(summaryKey(summary.meetingId), toBlocks(summary.doc));
}

/**
 * Shows a summary that was written or changed elsewhere. What a person is
 * writing meanwhile is saved first, and the app keeps it as an earlier one.
 */
async function refresh(meetingId: string): Promise<void> {
  const key = summaryKey(meetingId);
  if (!draftOf(key)) return forgetInfo(meetingId);
  await whenSaved(key);
  let now = await api.getSummaryDocument(meetingId);
  if (now.revision !== infoOf(meetingId)?.revision) {
    await saveNotes(key);
    now = await api.getSummaryDocument(meetingId);
  }
  const info = infoOf(meetingId);
  if (!info || !draftOf(key)) return;
  if (info.replaced) notify("There is a newer summary. What you wrote is kept in its history.");
  if (info.replaced || now.revision !== info.revision) show(now);
  else keepInfo(now);
}

export const refreshSummaries = coalesce(async () => {
  for (const meetingId of Object.keys(useSummaryInfo.getState())) await refresh(meetingId).catch(() => undefined);
});

/** Brings an earlier summary back. The present one takes its place in the list. */
export async function restoreSummary(meetingId: string, version: number): Promise<void> {
  await saveNotes(summaryKey(meetingId));
  show(await api.restoreSummaryVersion(meetingId, version));
}
