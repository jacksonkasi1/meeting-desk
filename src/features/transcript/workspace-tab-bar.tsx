import { Columns2, LoaderCircle } from "lucide-react";
import type { ReactNode } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { type TabItem, TabList } from "@/components/ui/tabs";
import type { SideBySide } from "./use-side-by-side";
import { type MeetingView, type ViewTab, VIEWS } from "./use-view";

interface WorkspaceTabBarProps {
  /** A small wheel turns beside Transcript while words are arriving. */
  wordsArriving?: boolean;
  /** And beside Summary while one is being written. */
  summarising?: boolean;
  sideBySide: SideBySide;
  /** The tabs from left to right. ⌘1 to ⌘3 follow it. */
  order?: ViewTab[];
  /** At the end of the line, such as the language of a recording. */
  aside?: ReactNode;
}

/** Shared tab row for a meeting while recording and afterwards. */
export function WorkspaceTabBar({ wordsArriving = false, summarising = false, sideBySide, order = VIEWS, aside }: WorkspaceTabBarProps) {
  const working: Partial<Record<MeetingView, boolean>> = { transcript: wordsArriving, summary: summarising };
  const tabs: TabItem[] = order.map((view, index) => ({
    ...view,
    shortcut: `⌘${index + 1}`,
    after: working[view.id] && <LoaderCircle className="size-3 animate-spin text-accent-text" />,
  }));
  return (
    <div className="flex items-end justify-between gap-2 border-b border-line">
      <TabList label="Meeting" tabs={tabs} className="min-w-0 flex-1 gap-4 border-none @sm:gap-6" />
      {aside && <div className="mb-1 flex shrink-0 items-center">{aside}</div>}
      {sideBySide.wide && (
        <IconButton
          label="Show side by side"
          hint={sideBySide.preferred ? "Show one view at a time" : "Show My notes beside this tab"}
          shortcut="⌥⌘S"
          aria-pressed={sideBySide.preferred}
          onClick={sideBySide.toggle}
          className="mb-1 size-titlebar shrink-0 aria-pressed:bg-accent-soft aria-pressed:text-accent-text"
        >
          <Columns2 />
        </IconButton>
      )}
    </div>
  );
}
