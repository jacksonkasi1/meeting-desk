import { Page } from "@/components/page";
import { Tabs } from "@/components/ui/tabs";
import { go, type SettingsTab } from "@/stores/nav";
import { useSettings } from "@/stores/settings";
import type { Settings } from "@/types";
import { GeneralSettings } from "./general-settings";
import { PrivacySettings } from "./privacy-settings";
import { RecordingSettings } from "./recording-settings";

export function SettingsScreen({ tab }: { tab: SettingsTab }) {
  const settings = useSettings((s) => s.settings);
  const save = useSettings((s) => s.update);
  if (!settings) return null;
  const panel = { settings, update: (patch: Partial<Settings>) => void save(patch) };
  return (
    <Page title="Settings">
      <Tabs<SettingsTab>
        label="Settings sections"
        value={tab}
        onChange={(next) => go({ name: "settings", tab: next })}
        tabs={[
          { id: "general", label: "General", content: <GeneralSettings {...panel} /> },
          { id: "recording", label: "Recording", content: <RecordingSettings {...panel} /> },
          { id: "privacy", label: "Privacy & storage", content: <PrivacySettings {...panel} /> },
        ]}
      />
    </Page>
  );
}
