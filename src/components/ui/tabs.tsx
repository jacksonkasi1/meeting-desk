import { Tabs as Radix } from "radix-ui";
import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { TAB, TAB_LIST } from "./tab-styles";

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
          className={cn(
            TAB,
            tab.icon && "inline-flex items-center gap-1.5 [&_svg]:size-4 [&_svg]:shrink-0",
            tab.activeClassName ?? "data-[state=active]:border-ink",
            "data-[state=active]:text-ink",
          )}
        >
          {tab.icon && (
            <span aria-hidden className={cn("inline-flex", tab.iconClassName)}>
              {tab.icon}
            </span>
          )}
          {tab.label}
        </Radix.Trigger>
      ))}
    </Radix.List>
  );
}
