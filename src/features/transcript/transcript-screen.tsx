import { useCallback } from "react";
import { COLUMN } from "@/components/page";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { useResource } from "@/hooks/use-resource";
import { api } from "@/services/api";
import { go } from "@/stores/nav";
import { Draft } from "./draft";
import { NoTranscript } from "./no-transcript";
import { TranscriptHeader } from "./transcript-header";
import { TranscriptView } from "./transcript-view";

export function TranscriptScreen({ meetingId }: { meetingId: string }) {
  const load = useCallback(() => api.getTranscript(meetingId), [meetingId]);
  const { data, error, reload, set } = useResource(load, "meetings-changed");

  if (!data) {
    if (!error) return null;
    return (
      <div className={`${COLUMN} pt-12`}>
        <ErrorNote
          error={error}
          action={
            <>
              <Button size="sm" onClick={() => go({ name: "meetings" })}>
                Back to Meetings
              </Button>
              <Button size="sm" onClick={reload}>
                Try again
              </Button>
            </>
          }
        />
      </div>
    );
  }
  if (data.segments.length > 0) return <TranscriptView transcript={data} onEdited={set} />;
  const pending = data.meeting.status === "queued" || data.meeting.status === "processing";
  const Body = pending ? Draft : NoTranscript;
  return (
    <div className="gutter h-full overflow-y-auto">
      <div className={COLUMN}>
        <TranscriptHeader meeting={data.meeting} tools={null} />
        <Body meeting={data.meeting} />
      </div>
    </div>
  );
}
