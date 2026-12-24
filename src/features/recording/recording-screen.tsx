import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { READING } from "@/components/page";
import { TabPanel, TabsRoot } from "@/components/ui/tabs";
import { NotesPage } from "@/features/notes/notes-page";
import { readPlace } from "@/features/transcript/talk-place";
import { useSideBySide } from "@/features/transcript/use-side-by-side";
import { type MeetingView, useReportView } from "@/features/transcript/use-view";
import { useViewKeys } from "@/features/transcript/use-view-keys";
import { PANEL, WorkspaceBody, WorkspaceHead, workspaceColumn } from "@/features/transcript/workspace-frame";
import { saveWorkspaceHandoff } from "@/features/transcript/workspace-handoff";
import { WorkspaceTabBar } from "@/features/transcript/workspace-tab-bar";
import { useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import type { RecordingStatus } from "@/types";
import { NotRecording } from "./not-recording";
import { RecordingBar } from "./recording-bar";
import { RecordingHeader } from "./recording-header";
import { RecordingSummary } from "./recording-summary";
import { useLiveWords } from "./use-live-words";
import { WordsPanel } from "./words-panel";

export function RecordingScreen() {
  const status = useRecording((s) => s.status);
  return status ? <ActiveRecording status={status} /> : <NotRecording />;
}

function ActiveRecording({ status }: { status: RecordingStatus }) {
  const [view, setView] = useState<MeetingView>("transcript");
  /** A new object for every link followed, so the same one works twice. */
  const target = useNav((s) => (s.route.name === "recording" ? s.route : null));
  const [followed, setFollowed] = useState<typeof target>(null);
  if (target !== followed) {
    setFollowed(target);
    if (target?.part) setView(target.part);
  }
  useViewKeys(setView);
  const [measured, sideBySide] = useSideBySide();
  const scroller = useRef<HTMLDivElement>(null);
  const shown = useRef(view);
  const live = useLiveWords(status);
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

  return (
    <TabsRoot
      ref={measured}
      value={view}
      onValueChange={(next) => setView(next as MeetingView)}
      className="@container relative flex h-full flex-col"
    >
      <WorkspaceHead sideBySide={sideBySide}>
        <RecordingHeader status={status} explanation={live.explanation} />
        <WorkspaceTabBar wordsArriving={live.arriving} sideBySide={sideBySide} />
      </WorkspaceHead>
      <WorkspaceBody meetingId={status.meetingId} view={view} sideBySide={sideBySide}>
        <TabPanel
          value="transcript"
          forceMount
          hidden={view !== "transcript"}
          className="flex min-h-0 flex-1 flex-col overflow-clip outline-none"
        >
          <WordsPanel live={live} scrollerRef={scroller} target={target} />
        </TabPanel>
        <TabPanel value="summary" className={PANEL}>
          <div className={`${READING} pt-6 pb-6`}>
            <RecordingSummary />
          </div>
        </TabPanel>
      </WorkspaceBody>
      <TabPanel value="notes" className={PANEL}>
        <div className={`${workspaceColumn(sideBySide)} flex min-h-full flex-col pt-6 pb-6`}>
          <NotesPage meetingId={status.meetingId} className="flex-1 pb-6" />
        </div>
      </TabPanel>
      <RecordingBar status={status} />
    </TabsRoot>
  );
}
