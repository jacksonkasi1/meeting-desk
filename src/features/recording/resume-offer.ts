import { useEffect } from "react";
import { recordMore } from "@/stores/nav";
import { offerRecording } from "@/stores/record-offer";
import type { Meeting } from "@/types";

/**
 * Whether a meeting can be recorded further. One that came from a file stays
 * what the file holds, and one that is still being written is left alone.
 */
export const canRecordMore = ({ origin, status }: Meeting): boolean =>
  origin === "recorded" && (status === "ready" || status === "needs_review" || status === "completed");

/** While a finished meeting is open, the Record button of the top bar goes on with it. */
export function useResumeOffer(meeting: Meeting | undefined): void {
  const id = meeting && canRecordMore(meeting) ? meeting.id : null;
  useEffect(() => {
    if (!id) return;
    offerRecording({ label: "Resume Recording", run: () => recordMore(id) });
    return () => offerRecording(null);
  }, [id]);
}
