import { AudioLines, CircleHelp, Cpu, type LucideIcon, Settings, Sparkles, StickyNote } from "lucide-react";
import { ActiveRecordingLink } from "@/app/active-recording-link";
import { ProcessingStatus } from "@/app/processing-status";
import { AppIcon } from "@/components/app-icon";
import { IconButton } from "@/components/ui/icon-button";
import { useRail } from "@/features/assistant/use-panel-space";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { cn } from "@/lib/cn";
import { windows } from "@/services/windows";
import { expandAssistant } from "@/stores/assistant";
import { type Route, useNav } from "@/stores/nav";
import { attempt } from "@/stores/toasts";

/** Meetings first; everything a person rarely needs sits at the bottom. */
export function Sidebar() {
  const route = useNav((s) => s.route.name);
  const go = useNav((s) => s.go);
  const open = useNav((s) => s.open);
  const collapsed = useRail();
  const item = (to: Destination) => ({ current: SECTION[route] === to, onClick: () => go({ name: to }) });
  return (
    <aside
      className={cn(
        "flex shrink-0 flex-col pb-2 transition-all duration-150",
        collapsed ? "w-rail px-2" : "w-sidebar px-3",
      )}
    >
      <div
        data-tauri-drag-region
        className={cn("flex items-center gap-2 pt-1.5 pb-5", collapsed ? "justify-center" : "px-2")}
      >
        <AppIcon className="pointer-events-none size-6 shrink-0" />
        {!collapsed && (
          <span className="pointer-events-none truncate text-heading font-semibold tracking-tight">
            Meeting Desk
          </span>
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
        <NavItem icon={Sparkles} current={route === "assistant"} onClick={expandAssistant}>
          Assistant
        </NavItem>
        <NavItem icon={StickyNote} onClick={() => void attempt(() => windows.openQuickNotes(null))}>
          Quick Notes
        </NavItem>
        <div className="flex-1 py-4">
          <ActiveRecordingLink />
        </div>
        <ProcessingStatus />
        <NavItem icon={Cpu} {...item("models")}>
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
  assistant: null,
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
  const collapsed = useRail();
  if (collapsed) {
    return (
      <IconButton
        label={children}
        side="right"
        data-nav-item
        aria-current={current ? "page" : undefined}
        onClick={onClick}
        className={cn(
          "mx-auto size-9 text-muted hover:text-ink",
          current && "bg-press text-ink hover:bg-press",
        )}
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
        "flex h-9 w-full shrink-0 items-center gap-2.5 rounded-control px-2.5 text-left text-label font-medium transition-colors",
        current ? "bg-press text-ink" : "text-ink/85 hover:bg-hover hover:text-ink",
      )}
    >
      <Icon
        aria-hidden
        strokeWidth={1.75}
        className={cn("size-4 shrink-0", current ? "text-ink" : "text-muted")}
      />
      <span className="flex-1 truncate">{children}</span>
    </button>
  );
}
