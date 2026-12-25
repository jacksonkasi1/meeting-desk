import { Tabs as Radix } from "radix-ui";
import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { TAB, TAB_LIST } from "./tab-styles";
import { Tooltip } from "./tooltip";

export const TabsRoot = Radix.Root;
export const TabPanel = Radix.Content;

export interface TabItem {
  id: string;
  label: string;
  icon?: ReactNode;
  /** Behind the name, such as a wheel while something is being written. */
  after?: ReactNode;
  /** What `after` means, for VoiceOver. */
  afterLabel?: string;
  /** Shown when the tab is pointed at, such as "⌘1". */
  shortcut?: string;
}

interface TabListProps {
  label: string;
  tabs: TabItem[];
  className?: string;
}

/** The same choice as a list down the side, for more places than fit on a line. In a narrow page only the icons. */
export function TabRail({ label, tabs, className }: TabListProps) {
  return (
    <Radix.List aria-label={label} className={cn("flex flex-col gap-0.5", className)}>
      {tabs.map((tab) => (
        <Radix.Trigger
          key={tab.id}
          value={tab.id}
          title={tab.label}
          className="flex h-8.5 items-center gap-2.5 rounded-card px-2.5 text-left text-label font-medium text-ink/85 transition-colors hover:bg-hover data-[state=active]:bg-press data-[state=active]:text-ink [&_svg]:size-4 [&_svg]:shrink-0 [&_svg]:stroke-[1.75] [&_svg]:text-muted"
        >
          {tab.icon && <span aria-hidden className="flex">{tab.icon}</span>}
          <span className="sr-only truncate @2xl:not-sr-only">{tab.label}</span>
        </Radix.Trigger>
      ))}
    </Radix.List>
  );
}

export function TabList({ label, tabs, className }: TabListProps) {
  return (
    <Radix.List aria-label={label} className={cn(TAB_LIST, className)}>
      {tabs.map((tab) => (
        <Radix.Trigger
          key={tab.id}
          value={tab.id}
          aria-keyshortcuts={tab.shortcut?.replace("⌘", "Meta+")}
          className={cn(
            TAB,
            tab.icon && "inline-flex items-center gap-1.5 [&_svg]:size-4 [&_svg]:shrink-0",
            "data-[state=active]:border-accent data-[state=active]:text-ink",
          )}
        >
          <Hint tab={tab}>
            {tab.icon && (
              <span aria-hidden className="inline-flex">
                {tab.icon}
              </span>
            )}
            {tab.label}
            {tab.after && <span aria-hidden>{tab.after}</span>}
            {tab.afterLabel && <span className="sr-only">{`, ${tab.afterLabel}`}</span>}
          </Hint>
        </Radix.Trigger>
      ))}
    </Radix.List>
  );
}

/** Inside the tab: around it, the state of the tooltip would replace that of the tab. */
function Hint({ tab, children }: { tab: TabItem; children: ReactNode }) {
  if (!tab.shortcut) return children;
  return (
    <Tooltip content={tab.label} shortcut={tab.shortcut}>
      <span className="inline-flex items-center gap-1.5">{children}</span>
    </Tooltip>
  );
}
