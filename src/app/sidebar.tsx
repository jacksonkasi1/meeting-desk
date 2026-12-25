import { CircleHelp, Cpu, FileText, type LucideIcon, MessageCircle, Mic, Moon, Search, Settings, StickyNote, Sun, Trash2 } from "lucide-react";
import { ActiveRecordingLink } from "@/app/active-recording-link";
import { FolderNav } from "@/app/folder-nav";
import { NavItem } from "@/app/nav-item";
import { ProcessingStatus } from "@/app/processing-status";
import { AppIcon } from "@/components/app-icon";
import { IconButton } from "@/components/ui/icon-button";
import { useRail } from "@/features/assistant/use-panel-space";
import { useFilters } from "@/features/meetings/filters";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { useIsDark } from "@/hooks/use-theme";
import { cn } from "@/lib/cn";
import { windows } from "@/services/windows";
import { expandAssistant } from "@/stores/assistant";
import { type Route, useNav } from "@/stores/nav";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";

/** Search and meetings first, then the folders; everything a person rarely needs sits at the bottom. */
export function Sidebar() {
  const route = useNav((s) => s.route.name);
  const go = useNav((s) => s.go);
  const inFolder = useFilters((s) => s.folderId !== null);
  const collapsed = useRail();
  const place = (to: Destination) => ({ current: SECTION[route] === to, onClick: () => go({ name: to }) });
  const toMeetings = () => {
    useFilters.getState().show(null);
    go({ name: "meetings" });
  };
  return (
    <aside
      className={cn(
        "flex shrink-0 flex-col border-r border-line transition-all duration-150",
        collapsed ? "w-rail" : "w-sidebar",
      )}
    >
      <nav
        aria-label="Main"
        onKeyDown={onArrowKeys}
        className={cn("flex min-h-0 flex-1 flex-col gap-0.5 pt-4 pb-2", collapsed ? "px-1" : "px-2.5")}
      >
        <SearchButton />
        <NavItem
          icon={<Quiet icon={FileText} />}
          label="Meetings"
          current={SECTION[route] === "meetings" && !(route === "meetings" && inFolder)}
          onClick={toMeetings}
        />
        <NavItem icon={<Quiet icon={MessageCircle} />} label="Ask" current={route === "assistant"} onClick={expandAssistant} />
        <NavItem icon={<Quiet icon={Mic} />} label="Dictations" {...place("dictations")} />
        <NavItem
          icon={<Quiet icon={StickyNote} />}
          label="Quick Notes"
          onClick={() => void attempt(() => windows.openQuickNotes(null))}
        />
        {/* Many folders scroll by themselves; the places above and below stay. */}
        <div className={cn("min-h-0 flex-1 overflow-y-auto", collapsed ? "no-scrollbar -mx-1 px-1" : "-mx-2.5 px-2.5")}>
          <FolderNav />
        </div>
        <div className="py-1 empty:hidden">
          <ActiveRecordingLink />
        </div>
        <ProcessingStatus />
        <NavItem icon={<Quiet icon={Trash2} />} label="Trash" {...place("trash")} />
        <NavItem icon={<Quiet icon={Cpu} />} label="AI Models" {...place("models")} />
        <NavItem icon={<Quiet icon={Settings} />} label="Settings" {...place("settings")} />
      </nav>
      <SidebarFooter />
    </aside>
  );
}

type Destination = "meetings" | "dictations" | "trash" | "models" | "settings";

/** The menu entry each screen belongs to. */
const SECTION: Record<Route["name"], Destination | null> = {
  meetings: "meetings",
  transcript: "meetings",
  queue: "meetings",
  recording: null,
  assistant: null,
  dictations: "dictations",
  trash: "trash",
  models: "models",
  settings: "settings",
};

function Quiet({ icon: Icon }: { icon: LucideIcon }) {
  return <Icon aria-hidden strokeWidth={1.75} className="size-4 text-muted" />;
}

/** Looks like a field, and opens the search of everything. */
function SearchButton() {
  const collapsed = useRail();
  const search = () => useNav.getState().open("search");
  if (collapsed) return <NavItem icon={<Quiet icon={Search} />} label="Search" onClick={search} />;
  return (
    <button
      type="button"
      data-nav-item
      aria-label="Search"
      aria-keyshortcuts="Meta+K"
      onClick={search}
      className="mb-4 flex h-8.5 w-full shrink-0 items-center gap-2.5 rounded-control border border-line bg-field px-2.5 text-label font-medium transition-colors hover:bg-raised"
    >
      <Quiet icon={Search} />
      <span className="flex-1 text-left">Search</span>
      <kbd aria-hidden className="font-sans text-micro text-muted">⌘K</kbd>
    </button>
  );
}

/** Whose app this is, and the two things that belong to no page. */
function SidebarFooter() {
  const collapsed = useRail();
  const open = useNav((s) => s.open);
  return (
    <footer className={cn("flex h-footer shrink-0 items-center gap-2 border-t border-line", collapsed ? "justify-center" : "px-4")}>
      <AppIcon className="size-5.5 shrink-0" />
      {!collapsed && (
        <>
          <span className="min-w-0 flex-1 truncate text-body font-semibold tracking-tight">Meeting Desk</span>
          <ThemeButton />
          <IconButton label="Help" onClick={() => open("help")} className="-mr-1.5 size-titlebar [&_svg]:size-4">
            <CircleHelp />
          </IconButton>
        </>
      )}
    </footer>
  );
}

function ThemeButton() {
  const appearance = useSettings((s) => s.settings?.appearance ?? "system");
  const update = useSettings((s) => s.update);
  const dark = useIsDark(appearance);
  return (
    <IconButton
      label={dark ? "Switch to light" : "Switch to dark"}
      onClick={() => void update({ appearance: dark ? "light" : "dark" })}
      className="-mr-1.5 size-titlebar [&_svg]:size-4"
    >
      {dark ? <Sun /> : <Moon />}
    </IconButton>
  );
}
