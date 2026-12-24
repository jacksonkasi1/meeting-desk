import { Row, RowGroup } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { useSettings } from "@/stores/settings";
import type { Appearance } from "@/types";
import { FloatingSettings } from "./floating";
import type { PanelProps } from "./panel";
import { WritingSettings } from "./writing";

const APPEARANCES: { value: Appearance; label: string }[] = [
  { value: "system", label: "Match macOS" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

export function GeneralSettings({ settings, update }: PanelProps) {
  const version = useSettings((s) => s.info?.appVersion);
  return (
    <>
      <RowGroup>
        <Row title="Appearance">
          <Select
            label="Appearance"
            value={settings.appearance}
            options={APPEARANCES}
            onChange={(appearance) => update({ appearance })}
            className="w-56"
          />
        </Row>
        <Row title="Open at login">
          <Switch
            label="Open at login"
            checked={settings.startAtLogin}
            onChange={(startAtLogin) => update({ startAtLogin })}
          />
        </Row>
        <Row
          title="Keep running in the menu bar"
          description="Recording and transcribing continue when you close the window."
        >
          <Switch
            label="Keep running in the menu bar"
            checked={settings.closeToMenuBar}
            onChange={(closeToMenuBar) => update({ closeToMenuBar })}
          />
        </Row>
      </RowGroup>
      <FloatingSettings settings={settings} update={update} />
      <WritingSettings settings={settings} update={update} />
      {version && <p className="px-1 text-caption text-muted">Version {version}</p>}
    </>
  );
}
