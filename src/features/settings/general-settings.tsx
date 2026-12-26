import { Button } from "@/components/ui/button";
import { Row, RowGroup } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { useSettings } from "@/stores/settings";
import { openSetup } from "@/stores/setup";
import type { Appearance } from "@/types";
import { CalendarRow } from "./calendar-row";
import type { PanelProps } from "./panel";

const APPEARANCES: { value: Appearance; label: string }[] = [
  { value: "system", label: "Match macOS" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

export function GeneralSettings(props: PanelProps) {
  const { settings, update } = props;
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
        <CalendarRow {...props} />
        <Row title="Guided setup" description="Permissions, models and a first dictation, step by step.">
          <Button onClick={openSetup}>Open Setup</Button>
        </Row>
      </RowGroup>
      {version && <p className="px-1 text-caption text-muted">Version {version}</p>}
    </>
  );
}
