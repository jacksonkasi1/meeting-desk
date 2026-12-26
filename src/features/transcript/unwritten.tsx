import { NotebookPen } from "lucide-react";
import type { RefObject } from "react";
import { EmptyState } from "@/components/empty-state";
import { READING } from "@/components/page";
import { TabPanel } from "@/components/ui/tabs";
import type { Meeting } from "@/types";
import { Draft } from "./draft";
import { readPlace, type TalkPlace } from "./talk-place";
import { TranscriptHeader } from "./transcript-header";
import type { SideBySide } from "./use-side-by-side";
import type { MeetingView } from "./use-view";
import { PANEL, WorkspaceBody, WorkspaceHead } from "./workspace-frame";
import { WorkspaceTabBar } from "./workspace-tab-bar";

interface UnwrittenProps {
  meeting: Meeting;
  view: MeetingView;
  sideBySide: SideBySide;
  /** Kept up to date while the draft is read, for the transcript that follows. */
  placeRef: RefObject<TalkPlace | null>;
}

/** A meeting without a transcript, which can have thoughts and a draft all the same. */
export function Unwritten({ meeting, view, sideBySide, placeRef }: UnwrittenProps) {
  // Waiting can take long, so the wheel turns only while something is written.
  const working = meeting.status === "processing";
  return (
    <>
      <WorkspaceHead sideBySide={sideBySide}>
        <TranscriptHeader meeting={meeting} tools={null} />
        <WorkspaceTabBar wordsArriving={working} sideBySide={sideBySide} />
      </WorkspaceHead>
      <WorkspaceBody meetingId={meeting.id} view={view} sideBySide={sideBySide}>
        <TabPanel
          value="transcript"
          onScroll={(event) => (placeRef.current = readPlace(event.currentTarget))}
          className={PANEL}
        >
          <div className={`${READING} pt-3`}>
            <Draft meeting={meeting} place={placeRef} />
          </div>
        </TabPanel>
        <TabPanel value="summary" className={PANEL}>
          <div className={`${READING} pt-6`}>
            <EmptyState icon={NotebookPen} title="Your summary is written once the transcript is ready" />
          </div>
        </TabPanel>
      </WorkspaceBody>
    </>
  );
}
