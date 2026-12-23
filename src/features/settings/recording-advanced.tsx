import { CandidateLanguagePicker } from "@/components/language-picker";
import { Button } from "@/components/ui/button";
import { Row } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { AudioOptions } from "@/features/recording/advanced-audio";
import type { InputDevice, TrackSource } from "@/types";
import { AdvancedRows } from "./advanced-rows";
import type { PanelProps } from "./panel";

const IDLE = [
  { value: "0", label: "Right away" },
  { value: "60", label: "After 1 minute" },
  { value: "300", label: "After 5 minutes" },
  { value: "900", label: "After 15 minutes" },
];

/** Keeps a saved time that is not one of the usual choices. */
const idleOptions = (idle: string) =>
  IDLE.some((o) => o.value === idle)
    ? IDLE
    : [...IDLE, { value: idle, label: `After ${idle} seconds` }];

interface RecordingAdvancedProps extends PanelProps {
  liveOn: boolean;
  devices: InputDevice[] | null;
  sources: TrackSource[];
}

export function RecordingAdvanced(props: RecordingAdvancedProps) {
  const { settings, update, liveOn, devices, sources } = props;
  const idle = String(settings.idleUnloadSeconds);
  return (
    <AdvancedRows>
      <Row
        title="Languages to detect"
        description="Auto-detect picks only from these. A short list is more accurate."
      >
        {settings.candidateLanguages.length > 0 && (
          <Button size="sm" variant="ghost" onClick={() => update({ candidateLanguages: [] })}>
            Use all
          </Button>
        )}
        <CandidateLanguagePicker
          value={settings.candidateLanguages}
          onChange={(candidateLanguages) => update({ candidateLanguages })}
          className="w-56"
        />
      </Row>
      <Row
        title="Transcribe earlier meetings while recording"
        description={
          liveOn
            ? "Earlier meetings wait while the live transcript is on."
            : "Turn this off if it slows your Mac."
        }
      >
        <Switch
          label="Transcribe earlier meetings while recording"
          checked={settings.processWhileRecording && !liveOn}
          disabled={liveOn}
          onChange={(processWhileRecording) => update({ processWhileRecording })}
        />
      </Row>
      <Row title="Hardware acceleration" description="Makes transcribing faster.">
        <Switch
          label="Hardware acceleration"
          checked={settings.hardwareAcceleration}
          onChange={(hardwareAcceleration) => update({ hardwareAcceleration })}
        />
      </Row>
      <Row
        title="Free memory after use"
        description="Sooner leaves more for other apps, but the next meeting starts slower."
      >
        <Select
          label="Free memory after use"
          value={idle}
          options={idleOptions(idle)}
          onChange={(seconds) => update({ idleUnloadSeconds: Number(seconds) })}
          className="w-56"
        />
      </Row>
      <Row
        title="Meetings to transcribe at the same time"
        description="Two needs about twice the memory."
      >
        <Select
          label="Meetings to transcribe at the same time"
          value={String(settings.maxConcurrentJobs)}
          options={[
            { value: "1", label: "1" },
            { value: "2", label: "2" },
          ]}
          onChange={(jobs) => update({ maxConcurrentJobs: Number(jobs) })}
          className="w-56"
        />
      </Row>
      {devices && (
        <Row
          title="Microphone options"
          below={
            <AudioOptions
              devices={devices}
              sources={sources}
              onChange={(next) => update({ sources: next })}
            />
          }
        />
      )}
    </AdvancedRows>
  );
}
