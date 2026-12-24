import { useCallback, useEffect } from "react";
import { isWorking } from "@/features/summary/summary-progress";
import { useSummary } from "@/features/summary/use-summary";
import { useResource } from "@/hooks/use-resource";
import { api } from "@/services/api";
import { useLibrary } from "@/stores/library";
import { Frame } from "./frame";
import { MeetingTabs } from "./meeting-tabs";
import { NotetakerHeader } from "./notetaker-header";
import { RecordedSummary } from "./recorded-summary";
import { RecordedWords } from "./recorded-words";

/** The meeting that was just recorded: what is written of it so far. */
export function Recorded({ meetingId }: { meetingId: string }) {
  const load = useCallback(() => api.getTranscript(meetingId), [meetingId]);
  const { data: transcript } = useResource(load, "meetings-changed");
  const summary = useSummary(meetingId);
  const known = useLibrary((s) => s.meetings?.find(({ id }) => id === meetingId)?.title);
  useEffect(() => void useLibrary.getState().load(), []);
  const title = transcript?.meeting.title ?? known ?? "";
  const state = summary.data?.state;
  return (
    <Frame header={<NotetakerHeader title={title} path={`transcript/${meetingId}`} />}>
      <MeetingTabs
        key={meetingId}
        meetingId={meetingId}
        title={title}
        summarising={state !== undefined && isWorking(state)}
        transcript={<RecordedWords meetingId={meetingId} transcript={transcript} />}
        summary={<RecordedSummary meetingId={meetingId} transcript={transcript} summary={summary.data} />}
      />
    </Frame>
  );
}
