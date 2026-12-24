import { ChevronLeft, ChevronRight, PanelLeft } from "lucide-react";
import { PageToolsSlot } from "@/components/page-tools";
import { IconButton } from "@/components/ui/icon-button";
import { toggleSidebar, useRail } from "@/features/assistant/use-panel-space";
import { cn } from "@/lib/cn";
import { useNav } from "@/stores/nav";
import { usePageTitle } from "./use-page-title";

const TOOL = "size-titlebar text-muted hover:text-ink [&_svg]:size-4";

/** The strip that drags the window: where a person is, the ways back, and the actions of the page. */
export function TopBar() {
  const rail = useRail();
  return (
    <header data-tauri-drag-region className="flex h-topbar shrink-0 items-center border-b border-line pr-3">
      <div
        data-tauri-drag-region
        className={cn("flex h-full shrink-0 items-center pl-lights", rail ? "w-history-start" : "w-sidebar")}
      >
        <SidebarButton />
      </div>
      <History />
      <PageTitle />
      <PageToolsSlot />
    </header>
  );
}

function SidebarButton() {
  const label = useRail() ? "Show sidebar" : "Hide sidebar";
  return (
    <IconButton label={label} shortcut="⌘B" onClick={toggleSidebar} className={TOOL}>
      <PanelLeft strokeWidth={1.75} />
    </IconButton>
  );
}

function History() {
  const { back, forward } = useNav();
  const canBack = useNav((s) => s.past.length > 0);
  const canForward = useNav((s) => s.future.length > 0);
  return (
    <div className="ml-3 flex shrink-0 items-center">
      <IconButton label="Back" shortcut="⌘[" disabled={!canBack} onClick={back} className={TOOL}>
        <ChevronLeft />
      </IconButton>
      <IconButton label="Forward" shortcut="⌘]" disabled={!canForward} onClick={forward} className={TOOL}>
        <ChevronRight />
      </IconButton>
    </div>
  );
}

function PageTitle() {
  return (
    <p data-tauri-drag-region className="mx-2 min-w-0 flex-1 truncate text-label font-medium">
      {usePageTitle()}
    </p>
  );
}
