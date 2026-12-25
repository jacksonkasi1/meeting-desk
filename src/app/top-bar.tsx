import { ChevronLeft, ChevronRight } from "lucide-react";
import { PageToolsSlot } from "@/components/page-tools";
import { PanelHeadSlot } from "@/components/panel-head";
import { IconButton } from "@/components/ui/icon-button";
import { PanelIcon } from "@/components/ui/panel-icon";
import { toggleSidebar, useRail } from "@/features/assistant/use-panel-space";
import { Recorder } from "@/features/recording/recorder";
import { cn } from "@/lib/cn";
import { useNav } from "@/stores/nav";

const TOOL = "size-titlebar text-muted hover:text-ink [&_svg]:size-4";

/**
 * The strip that drags the window. It has no line below it: its start belongs
 * to the sidebar and the rest to the page, whose title names it. The ways back
 * come first, then the actions of the page, the recording that is running, and
 * at the very end the button of the panel at the right.
 */
export function TopBar() {
  const rail = useRail();
  return (
    <header data-tauri-drag-region className="relative flex h-topbar shrink-0 items-center bg-canvas">
      <div
        data-tauri-drag-region
        className={cn(
          "flex h-full shrink-0 items-center border-r pl-lights transition-[width,background-color,border-color] duration-panel",
          rail ? "w-history-start border-transparent" : "w-sidebar border-line bg-sidebar",
        )}
      >
        <SidebarButton open={!rail} />
      </div>
      <History />
      <div data-tauri-drag-region className="h-full min-w-0 flex-1" />
      <PageToolsSlot />
      <Recorder />
      <PanelHeadSlot />
    </header>
  );
}

/** Right after the buttons of the window, where it stays whether the sidebar shows its names or not. */
function SidebarButton({ open }: { open: boolean }) {
  return (
    <IconButton
      label={open ? "Hide sidebar" : "Show sidebar"}
      shortcut="⌘B"
      aria-expanded={open}
      onClick={toggleSidebar}
      className={cn(TOOL, "aria-expanded:bg-transparent aria-expanded:hover:bg-press/60")}
    >
      <PanelIcon side="left" open={open} />
    </IconButton>
  );
}

function History() {
  const { back, forward } = useNav();
  const canBack = useNav((s) => s.past.length > 0);
  const canForward = useNav((s) => s.future.length > 0);
  return (
    <div className="ml-4 flex shrink-0 items-center gap-0.5">
      <IconButton label="Back" shortcut="⌘[" disabled={!canBack} onClick={back} className={TOOL}>
        <ChevronLeft />
      </IconButton>
      <IconButton label="Forward" shortcut="⌘]" disabled={!canForward} onClick={forward} className={TOOL}>
        <ChevronRight />
      </IconButton>
    </div>
  );
}
