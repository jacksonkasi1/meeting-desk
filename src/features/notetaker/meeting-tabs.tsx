import { type ReactNode, useState } from "react";
import { COLUMN } from "@/components/page";
import { TabPanel, TabsRoot } from "@/components/ui/tabs";
import { TextPage } from "@/features/notes/text-page";
import type { SideBySide } from "@/features/transcript/use-side-by-side";
import { type MeetingView, useReportView } from "@/features/transcript/use-view";
import { useViewKeys } from "@/features/transcript/use-view-keys";
import { PANEL } from "@/features/transcript/workspace-frame";
import { WorkspaceTabBar } from "@/features/transcript/workspace-tab-bar";
import { useNav } from "@/stores/nav";

interface MeetingTabsProps {
  meetingId: string;
  title: string;
  wordsArriving?: boolean;
  summarising?: boolean;
  /** Both scroll by themselves. */
  transcript: ReactNode;
  summary: ReactNode;
}

/** There is only room for one. */
const ONE: SideBySide = { wide: false, preferred: false, active: false, toggle: () => undefined, room: 0 };

/** The three parts of a meeting, as in the main window. */
export function MeetingTabs(props: MeetingTabsProps) {
  const { meetingId, title, wordsArriving, summarising, transcript, summary } = props;
  const [view, setView] = useState<MeetingView>("notes");
  /** A new object for every source that is followed, so the same one works twice. */
  const target = useNav((s) => ("part" in s.route ? s.route : null));
  const [followed, setFollowed] = useState(target);
  if (target !== followed) {
    setFollowed(target);
    if (target?.part) setView(target.part);
  }
  useViewKeys(setView);
  useReportView(meetingId, title, view);
  return (
    <TabsRoot
      value={view}
      onValueChange={(next) => setView(next as MeetingView)}
      className="@container flex min-h-0 flex-1 flex-col"
    >
      <div className="shrink-0 px-3 pt-1">
        <WorkspaceTabBar wordsArriving={wordsArriving} summarising={summarising} sideBySide={ONE} />
      </div>
      <TabPanel value="notes" className={PANEL}>
        <div className={`${COLUMN} flex min-h-full flex-col pt-4 pb-3`}>
          <TextPage textKey={meetingId} asked={0} className="flex-1" />
        </div>
      </TabPanel>
      <TabPanel value="transcript" className="flex min-h-0 flex-1 flex-col overflow-clip outline-none">
        {transcript}
      </TabPanel>
      <TabPanel value="summary" className={PANEL}>
        {summary}
      </TabPanel>
    </TabsRoot>
  );
}
