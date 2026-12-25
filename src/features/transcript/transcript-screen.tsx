import { useCallback, useEffect, useLayoutEffect, useRef } from "react";
import { COLUMN, READING } from "@/components/page";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { TabPanel, TabsRoot } from "@/components/ui/tabs";
import { AskBar } from "@/features/assistant/ask-bar";
import { NotesPage } from "@/features/notes/notes-page";
import { useResumeOffer } from "@/features/recording/resume-offer";
import { useSummary } from "@/features/summary/use-summary";
import { useResource } from "@/hooks/use-resource";
import { meetingFacts } from "@/lib/format";
import { api } from "@/services/api";
import { go } from "@/stores/nav";
import type { TalkPlace } from "./talk-place";
import { TranscriptView } from "./transcript-view";
import { Unwritten } from "./unwritten";
import { useSideBySide } from "./use-side-by-side";
import { type MeetingView, useReportView, useTarget, useView } from "./use-view";
import { useViewKeys } from "./use-view-keys";
import { PANEL, workspaceColumn } from "./workspace-frame";
import { dropWorkspaceHandoff, peekWorkspaceHandoff } from "./workspace-handoff";

interface TranscriptScreenProps {
  meetingId: string;
  /** What a person searched for when they chose this meeting. */
  find?: string;
}

export function TranscriptScreen({ meetingId, find }: TranscriptScreenProps) {
  const load = useCallback(() => api.getTranscript(meetingId), [meetingId]);
  const { data, error, reload, set } = useResource(load, "meetings-changed");
  const summary = useSummary(meetingId);
  // Whether there is a summary decides what opens, so that comes first.
  const ready = data?.segments.length === 0 || !!summary.data || !!summary.error;
  const target = useTarget(meetingId);
  const [view, setView] = useView(ready, data, summary.data, find, target);
  useViewKeys(setView);
  const [measured, sideBySide] = useSideBySide();
  // Where the recording was being read when it stopped.
  const place = useRef<TalkPlace | null>(null);
  // Not while rendering: the recording that remembers it is still on the screen then.
  useLayoutEffect(() => {
    place.current = peekWorkspaceHandoff(meetingId)?.place ?? null;
  }, [meetingId]);
  useReportView(meetingId, data?.meeting.title, view);
  useResumeOffer(data?.meeting);

  const chosen = view !== null;
  useEffect(() => {
    if (chosen) dropWorkspaceHandoff(meetingId);
  }, [chosen, meetingId]);

  if (!data) {
    if (!error) return null;
    return (
      <div className="@container">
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
      </div>
    );
  }
  if (view === null) return null;
  const written = data.segments.length > 0;
  return (
    <TabsRoot
      ref={measured}
      value={view}
      onValueChange={(next) => setView(next as MeetingView)}
      className="@container flex h-full flex-col"
    >
      {written ? (
        <TranscriptView
          transcript={data}
          summary={summary}
          view={view}
          sideBySide={sideBySide}
          target={target}
          place={place}
          onView={setView}
          onEdited={set}
        />
      ) : (
        <Unwritten meeting={data.meeting} view={view} sideBySide={sideBySide} placeRef={place} />
      )}
      {/* Beside both, so that writing goes on when the transcript arrives. */}
      <TabPanel value="notes" className={PANEL}>
        <div className={`${workspaceColumn(sideBySide)} flex min-h-full flex-col pt-6`}>
          <NotesPage meetingId={meetingId} className="flex-1" />
        </div>
      </TabPanel>
      {written && <AskBar column={READING} facts={meetingFacts(data.meeting)} />}
    </TabsRoot>
  );
}
