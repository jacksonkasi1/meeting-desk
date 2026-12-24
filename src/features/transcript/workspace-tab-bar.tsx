import { AudioLines, Columns2, NotebookPen, PenLine } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { type TabItem, TabList } from "@/components/ui/tabs";
import { cn } from "@/lib/cn";
import type { SideBySide } from "./use-side-by-side";
import { VIEWS } from "./use-view";

interface WorkspaceTabBarProps {
  /** Gently animates the Transcript icon while words are arriving. */
  wordsArriving?: boolean;
  /** Gently animates the Summary icon while a summary is being written. */
  summarising?: boolean;
  sideBySide: SideBySide;
}

/** Shared tab row for a meeting while recording and afterwards. */
export function WorkspaceTabBar({
  wordsArriving = false,
  summarising = false,
  sideBySide,
}: WorkspaceTabBarProps) {
  const tabs: TabItem[] = VIEWS.map((item, index) => {
    const view = { ...item, shortcut: `⌘${index + 1}` };
    if (view.id === "notes") {
      return {
        ...view,
        icon: <PenLine />,
        iconClassName: "text-tab-thoughts",
        activeClassName: "data-[state=active]:border-tab-thoughts",
      };
    }
    if (view.id === "transcript") {
      return {
        ...view,
        icon: <AudioLines className={cn(wordsArriving && "animate-soft-pulse")} />,
        iconClassName: "text-tab-transcript",
        activeClassName: "data-[state=active]:border-tab-transcript",
      };
    }
    return {
      ...view,
      icon: <NotebookPen className={cn(summarising && "animate-soft-pulse")} />,
      iconClassName: "text-tab-summary",
      activeClassName: "data-[state=active]:border-tab-summary",
    };
  });

  return (
    <div className="flex items-end justify-between gap-2 border-b border-line">
      <TabList label="Meeting" tabs={tabs} className="min-w-0 flex-1 gap-3 border-none @sm:gap-6" />
      {sideBySide.wide && (
        <IconButton
          label="Show side by side"
          hint={sideBySide.preferred ? "Show one view at a time" : "Show My thoughts beside this tab"}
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
