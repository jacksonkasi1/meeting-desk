import { useCallback } from "react";
import { COLUMN } from "@/components/page";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { TabList, TabPanel, TabsRoot } from "@/components/ui/tabs";
import { NotesPage } from "@/features/notes/notes-page";
import { useSummary } from "@/features/summary/use-summary";
import { useResource } from "@/hooks/use-resource";
import { api } from "@/services/api";
import { go } from "@/stores/nav";
import type { Meeting } from "@/types";
import { Draft } from "./draft";
import { NoTranscript } from "./no-transcript";
import { TranscriptHeader } from "./transcript-header";
import { TranscriptView } from "./transcript-view";
import { type MeetingView, useView, VIEWS } from "./use-view";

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
  const [view, setView] = useView(ready, data, summary.data, find);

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
  if (view === null) return null;
  const written = data.segments.length > 0;
  return (
    <TabsRoot
      value={view}
      onValueChange={(next) => setView(next as MeetingView)}
      className="flex h-full flex-col"
    >
      {written ? (
        <TranscriptView transcript={data} summary={summary} view={view} onView={setView} onEdited={set} />
      ) : (
        <Unwritten meeting={data.meeting} />
      )}
      {/* Beside both, so that writing goes on when the transcript arrives. */}
      <TabPanel value="notes" className="gutter min-h-0 flex-1 overflow-y-auto outline-none">
        <div className={`${COLUMN} h-full pt-6`}>
          <NotesPage meetingId={meetingId} className="max-w-2xl pb-6" />
        </div>
      </TabPanel>
    </TabsRoot>
  );
}

/** A meeting without a transcript, which can have notes all the same. */
function Unwritten({ meeting }: { meeting: Meeting }) {
  const pending = meeting.status === "queued" || meeting.status === "processing";
  const Body = pending ? Draft : NoTranscript;
  return (
    <>
      <div className="gutter shrink-0 overflow-hidden">
        <div className={COLUMN}>
          <TranscriptHeader meeting={meeting} tools={null} />
          <TabList label="Meeting" tabs={VIEWS.filter(({ id }) => id !== "summary")} />
        </div>
      </div>
      <TabPanel value="transcript" className="gutter min-h-0 flex-1 overflow-y-auto outline-none">
        <div className={`${COLUMN} pt-4`}>
          <Body meeting={meeting} />
        </div>
      </TabPanel>
    </>
  );
}
