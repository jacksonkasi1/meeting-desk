import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { COLUMN } from "@/components/page";
import { TabPanel, TabsRoot } from "@/components/ui/tabs";
import { LiveFeed } from "@/features/live/live-feed";
import { NotesPage } from "@/features/notes/notes-page";
import { readPlace } from "@/features/transcript/talk-place";
import { useSideBySide } from "@/features/transcript/use-side-by-side";
import { type MeetingView, useReportView } from "@/features/transcript/use-view";
import { PANEL, WorkspaceBody, WorkspaceHead, workspaceColumn } from "@/features/transcript/workspace-frame";
import { saveWorkspaceHandoff } from "@/features/transcript/workspace-handoff";
import { WorkspaceTabBar } from "@/features/transcript/workspace-tab-bar";
import { useLiveTranscript } from "@/hooks/use-live-transcript";
import { useSpeakerModelMissing, useSpeechModelMissing } from "@/stores/models";
import { useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import { useSettings } from "@/stores/settings";
import type { LiveLine, RecordingStatus } from "@/types";
import { explain, waitingFor } from "./explain";
import { NotRecording } from "./not-recording";
import { RecordingBar } from "./recording-bar";
import { RecordingHeader } from "./recording-header";
import { RecordingSummary } from "./recording-summary";
import { SoundView } from "./sound-view";

const NO_LINES: LiveLine[] = [];

export function RecordingScreen() {
  const status = useRecording((s) => s.status);
  return status ? <ActiveRecording status={status} /> : <NotRecording />;
}

function ActiveRecording({ status }: { status: RecordingStatus }) {
  const [view, setView] = useState<MeetingView>("transcript");
  const [measured, sideBySide] = useSideBySide();
  const scroller = useRef<HTMLDivElement>(null);
  const shown = useRef(view);
  const live = useLiveTranscript(status.meetingId);
  const expected = useSettings(
    (s) => !!s.settings?.liveTranscript && !!s.info?.liveTranscriptSupported,
  );
  const modelMissing = useSpeechModelMissing();
  const speakersFollow = !useSpeakerModelMissing();
  useReportView(status.meetingId, status.title, view);

  useEffect(() => {
    shown.current = view;
  }, [view]);
  // However it was stopped, the meeting opens where it was being read.
  useLayoutEffect(
    () => () => {
      // A last level can still arrive after the stop, so the page that opens counts too.
      const { route } = useNav.getState();
      const stopped = route.name === "transcript" && route.id === status.meetingId;
      if (!stopped && useRecording.getState().status) return;
      const place = scroller.current && shown.current === "transcript" ? readPlace(scroller.current) : null;
      saveWorkspaceHandoff(status.meetingId, { view: shown.current, place });
    },
    [status.meetingId],
  );

  // Until the backend answers, the settings say whether words are coming.
  const words = live
    ? live.state !== "off" || live.lines.length > 0
    : live === undefined && expected && !modelMissing;
  const { phase } = status;
  const explanation =
    words || phase === "paused" || phase === "stopping"
      ? explain(phase, live ?? null, speakersFollow)
      : "";
  const wordsArriving = phase === "recording" && words && live?.state === "on";

  return (
    <TabsRoot
      ref={measured}
      value={view}
      onValueChange={(next) => setView(next as MeetingView)}
      className="@container relative flex h-full flex-col"
    >
      <WorkspaceHead sideBySide={sideBySide}>
        <RecordingHeader status={status} explanation={explanation} />
        <WorkspaceTabBar wordsArriving={wordsArriving} sideBySide={sideBySide} />
      </WorkspaceHead>
      <WorkspaceBody meetingId={status.meetingId} view={view} sideBySide={sideBySide}>
        <TabPanel
          value="transcript"
          forceMount
          hidden={view !== "transcript"}
          className="flex min-h-0 flex-1 flex-col overflow-hidden outline-none"
        >
          {words ? (
            <LiveFeed
              lines={live?.lines ?? NO_LINES}
              waiting={waitingFor(phase, live ?? null)}
              scrollerRef={scroller}
            />
          ) : (
            <SoundView
              message={modelMissing ? "" : (live?.message ?? "The transcript is written after you stop.")}
            />
          )}
        </TabPanel>
        <TabPanel value="summary" className={PANEL}>
          <div className={`${COLUMN} pt-6 pb-20`}>
            <RecordingSummary />
          </div>
        </TabPanel>
      </WorkspaceBody>
      <TabPanel value="notes" className={PANEL}>
        <div className={`${workspaceColumn(sideBySide)} flex min-h-full flex-col pt-6 pb-20`}>
          <NotesPage meetingId={status.meetingId} className="max-w-2xl flex-1 pb-6" />
        </div>
      </TabPanel>
      <RecordingBar status={status} />
    </TabsRoot>
  );
}
