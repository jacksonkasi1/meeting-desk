import { ChevronLeft, ChevronRight } from "lucide-react";
import { PageToolsSlot } from "@/components/page-tools";
import { PanelHeadSlot } from "@/components/panel-head";
import { IconButton } from "@/components/ui/icon-button";
import { PanelIcon } from "@/components/ui/panel-icon";
import { toggleSidebar, useRail } from "@/features/assistant/use-panel-space";
import { Recorder } from "@/features/recording/recorder";
import { cn } from "@/lib/cn";
import { useFullScreen } from "@/stores/full-screen";
import { useNav } from "@/stores/nav";

const TOOL = "size-titlebar shrink-0 text-muted hover:text-ink [&_svg]:size-4";

/**
 * The strip that drags the window. It has no line below it: its start belongs
 * to the sidebar and the rest to the page, whose title names it. The buttons
 * of the window, the sidebar button and the ways back stand close together on
 * one line, then come the actions of the page, the recording that is running,
 * and at the very end the button of the panel at the right.
 */
export function TopBar() {
  const rail = useRail();
  // A window that fills the screen has no buttons of its own to make room for.
  const full = useFullScreen();
  return (
    <header data-tauri-drag-region className="relative flex h-topbar shrink-0 items-center bg-canvas">
      <div
        data-tauri-drag-region
        className={cn(
          "flex h-full shrink-0 items-center border-r transition-[width,padding,background-color,border-color] duration-panel",
          // In their room the button stands above the icons of the sidebar.
          full ? (rail ? "pl-2" : "pl-3.5") : "pl-lights",
          rail ? "w-bar-start border-transparent" : "w-sidebar border-line bg-sidebar",
        )}
      >
        <SidebarButton open={!rail} />
        <History />
      </div>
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

/** Beside the sidebar button, as far from it as the two are from each other. */
function History() {
  const { back, forward } = useNav();
  const canBack = useNav((s) => s.past.length > 0);
  const canForward = useNav((s) => s.future.length > 0);
  return (
    <>
      <IconButton label="Back" shortcut="⌘[" disabled={!canBack} onClick={back} className={TOOL}>
        <ChevronLeft />
      </IconButton>
      <IconButton label="Forward" shortcut="⌘]" disabled={!canForward} onClick={forward} className={TOOL}>
        <ChevronRight />
      </IconButton>
    </>
  );
}
