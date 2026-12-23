import { AudioLines, CircleHelp, type LucideIcon, Settings, Sparkles } from "lucide-react";
import { ActiveRecordingLink } from "@/app/active-recording-link";
import { ProcessingStatus } from "@/app/processing-status";
import { AppIcon } from "@/components/app-icon";
import { IconButton } from "@/components/ui/icon-button";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { cn } from "@/lib/cn";
import { useLayout } from "@/stores/layout";
import { type Route, useNav } from "@/stores/nav";

/** Meetings first; everything a person rarely needs sits at the bottom. */
export function Sidebar() {
  const route = useNav((s) => s.route.name);
  const go = useNav((s) => s.go);
  const open = useNav((s) => s.open);
  const collapsed = useLayout((s) => s.collapsed);
  const item = (to: Destination) => ({ current: SECTION[route] === to, onClick: () => go({ name: to }) });
  return (
    <aside className={cn("flex shrink-0 flex-col px-3 pb-1", collapsed ? "w-rail" : "w-sidebar")}>
      <div data-tauri-drag-region className={cn("flex items-center gap-2.5 pt-2 pb-6", collapsed ? "justify-center" : "px-2")}>
        <AppIcon className="pointer-events-none size-7" />
        {!collapsed && (
          <span className="pointer-events-none text-heading font-semibold">Meeting Desk</span>
        )}
      </div>
      <nav
        aria-label="Main"
        onKeyDown={onArrowKeys}
        // The margin leaves room for focus outlines, which scrolling cuts off.
        className="-m-1 flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto p-1"
      >
        <NavItem icon={AudioLines} {...item("meetings")}>
          Meetings
        </NavItem>
        <div className="flex-1 py-4">
          <ActiveRecordingLink />
        </div>
        <ProcessingStatus />
        <NavItem icon={Sparkles} {...item("models")}>
          AI Models
        </NavItem>
        <NavItem icon={Settings} {...item("settings")}>
          Settings
        </NavItem>
        <NavItem icon={CircleHelp} onClick={() => open("help")}>
          Help
        </NavItem>
      </nav>
    </aside>
  );
}

type Destination = "meetings" | "models" | "settings";

/** The menu entry each screen belongs to. */
const SECTION: Record<Route["name"], Destination | null> = {
  meetings: "meetings",
  transcript: "meetings",
  queue: "meetings",
  recording: null,
  models: "models",
  settings: "settings",
};

interface NavItemProps {
  icon: LucideIcon;
  current?: boolean;
  onClick: () => void;
  children: string;
}

function NavItem({ icon: Icon, current = false, onClick, children }: NavItemProps) {
  const collapsed = useLayout((s) => s.collapsed);
  if (collapsed) {
    return (
      <IconButton
        label={children}
        data-nav-item
        aria-current={current ? "page" : undefined}
        onClick={onClick}
        className={cn("h-9 w-full text-ink", current && "bg-press hover:bg-press")}
      >
        <Icon aria-hidden strokeWidth={1.75} />
      </IconButton>
    );
  }
  return (
    <button
      type="button"
      data-nav-item
      aria-current={current ? "page" : undefined}
      onClick={onClick}
      className={cn(
        "flex h-9 w-full shrink-0 items-center gap-3 rounded-control px-2.5 text-left font-medium transition-colors",
        current ? "bg-press" : "hover:bg-hover",
      )}
    >
      <Icon aria-hidden strokeWidth={1.75} className="size-4.5" />
      <span className="flex-1 truncate">{children}</span>
    </button>
  );
}
