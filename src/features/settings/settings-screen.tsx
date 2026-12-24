import { type ComponentType, useLayoutEffect, useRef } from "react";
import { Page } from "@/components/page";
import { TabList, TabPanel, TabsRoot } from "@/components/ui/tabs";
import { go, type SettingsTab } from "@/stores/nav";
import { useSettings } from "@/stores/settings";
import type { Settings } from "@/types";
import { GeneralSettings } from "./general-settings";
import type { PanelProps } from "./panel";
import { PrivacySettings } from "./privacy-settings";
import { RecordingSettings } from "./recording-settings";

const TABS: { id: SettingsTab; label: string; Panel: ComponentType<PanelProps> }[] = [
  { id: "general", label: "General", Panel: GeneralSettings },
  { id: "recording", label: "Recording", Panel: RecordingSettings },
  { id: "privacy", label: "Privacy & storage", Panel: PrivacySettings },
];

export function SettingsScreen({ tab }: { tab: SettingsTab }) {
  const settings = useSettings((s) => s.settings);
  const save = useSettings((s) => s.update);
  const body = useRef<HTMLDivElement>(null);
  // Every tab starts at its top.
  useLayoutEffect(() => {
    if (body.current) body.current.scrollTop = 0;
  }, [tab]);
  if (!settings) return null;
  const update = (patch: Partial<Settings>) => void save(patch);
  return (
    <TabsRoot
      value={tab}
      onValueChange={(next) => go({ name: "settings", tab: next as SettingsTab })}
      className="h-full"
    >
      <Page
        bodyRef={body}
        title="Settings"
        header={<TabList label="Settings sections" tabs={TABS} />}
      >
        {TABS.map(({ id, Panel }) => (
          <TabPanel key={id} value={id} className="outline-none">
            <Panel settings={settings} update={update} />
          </TabPanel>
        ))}
      </Page>
    </TabsRoot>
  );
}
