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
  /** Quiet colour token class applied to the tab icon. */
  iconClassName?: string;
  /** Underline colour token class when this tab is active. */
  activeClassName?: string;
  /** Shown when the tab is pointed at, such as "⌘1". */
  shortcut?: string;
}

interface TabListProps {
  label: string;
  tabs: TabItem[];
  className?: string;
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
            tab.activeClassName ?? "data-[state=active]:border-ink",
            "data-[state=active]:text-ink",
          )}
        >
          <Hint tab={tab}>
            {tab.icon && (
              <span aria-hidden className={cn("inline-flex", tab.iconClassName)}>
                {tab.icon}
              </span>
            )}
            {tab.label}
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
