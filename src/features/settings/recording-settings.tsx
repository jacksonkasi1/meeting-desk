import { LanguagePicker } from "@/components/language-picker";
import { Row, RowGroup } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import { connectedSources } from "@/lib/sources";
import { useDevices } from "@/features/recording/use-devices";
import { useSettings } from "@/stores/settings";
import type { PanelProps } from "./panel";
import { MicrophonesRow } from "./microphones-row";
import { RecordingAdvanced } from "./recording-advanced";

export function RecordingSettings({ settings, update }: PanelProps) {
  const liveSupported = useSettings((s) => s.info?.liveTranscriptSupported ?? true);
  const input = useDevices();
  const sources = input.devices ? connectedSources(settings.sources, input.devices) : [];
  const liveOn = liveSupported && settings.liveTranscript;
  return (
    <>
      <RowGroup>
        <MicrophonesRow
          input={input}
          sources={sources}
          onChange={(next) => update({ sources: next })}
        />
        <Row title="Default language">
          <LanguagePicker
            value={settings.defaultLanguage}
            onChange={(defaultLanguage) => update({ defaultLanguage })}
            className="w-56"
          />
        </Row>
        <Row
          title="Live transcript"
          description={
            liveSupported
              ? "Shows words while you record. The final version, with speakers, comes after."
              : "This Mac isn't powerful enough to show words while you record. You still get a transcript after."
          }
        >
          <Switch
            label="Live transcript"
            checked={liveOn}
            disabled={!liveSupported}
            onChange={(liveTranscript) => update({ liveTranscript })}
          />
        </Row>
      </RowGroup>
      <RecordingAdvanced
        settings={settings}
        update={update}
        liveOn={liveOn}
        devices={input.devices}
        sources={sources}
      />
    </>
  );
}
