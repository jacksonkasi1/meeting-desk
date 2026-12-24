import { Tabs as Radix } from "radix-ui";
import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { TAB, TAB_LIST } from "./tab-styles";

export interface Tab<T extends string> {
  id: T;
  label: string;
  content: ReactNode;
}

interface TabsProps<T extends string> {
  label: string;
  value: T;
  tabs: Tab<T>[];
  onChange: (tab: T) => void;
}

/** For a screen that lays out the list and the panels itself. */
export const TabsRoot = Radix.Root;
export const TabPanel = Radix.Content;

interface TabListProps {
  label: string;
  tabs: Pick<Tab<string>, "id" | "label">[];
  className?: string;
}

export function TabList({ label, tabs, className }: TabListProps) {
  return (
    <Radix.List aria-label={label} className={cn(TAB_LIST, className)}>
      {tabs.map((tab) => (
        <Radix.Trigger
          key={tab.id}
          value={tab.id}
          className={cn(TAB, "data-[state=active]:border-ink data-[state=active]:text-ink")}
        >
          {tab.label}
        </Radix.Trigger>
      ))}
    </Radix.List>
  );
}

export function Tabs<T extends string>({ label, value, tabs, onChange }: TabsProps<T>) {
  return (
    <Radix.Root value={value} onValueChange={(next) => onChange(next as T)}>
      <TabList label={label} tabs={tabs} className="mb-5" />
      {tabs.map((tab) => (
        <Radix.Content key={tab.id} value={tab.id} className="outline-none">
          {tab.content}
        </Radix.Content>
      ))}
    </Radix.Root>
  );
}
