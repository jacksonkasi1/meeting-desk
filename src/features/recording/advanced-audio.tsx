import { useId } from "react";
import { Disclosure } from "@/components/ui/disclosure";
import { DraftInput } from "@/components/ui/draft-input";
import { Switch } from "@/components/ui/switch";
import type { InputDevice, TrackSource } from "@/types";

interface AdvancedAudioProps {
  devices: InputDevice[];
  sources: TrackSource[];
  onChange: (sources: TrackSource[]) => void;
}

export function AdvancedAudio(props: AdvancedAudioProps) {
  return (
    <Disclosure label="Advanced">
      <AudioOptions {...props} />
    </Disclosure>
  );
}

/** The options alone, for a place that is already closed until asked for. */
export function AudioOptions({ devices, sources, onChange }: AdvancedAudioProps) {
  const update = (deviceId: string, patch: Partial<TrackSource>) =>
    onChange(sources.map((s) => (s.deviceId === deviceId ? { ...s, ...patch } : s)));

  return (
    <div className="space-y-4">
      {sources.length === 0 && (
        <p className="text-label text-muted">Choose a microphone to change its settings.</p>
      )}
      {sources.map((source) => {
        const device = devices.find((d) => d.id === source.deviceId);
        return (
          device && (
            <SourceOptions
              key={device.id}
              device={device}
              source={source}
              named={devices.length > 1}
              onChange={(patch) => update(device.id, patch)}
            />
          )
        );
      })}
    </div>
  );
}

interface SourceOptionsProps {
  device: InputDevice;
  source: TrackSource;
  /** Whether its name is needed to tell it from others. */
  named: boolean;
  onChange: (patch: Partial<TrackSource>) => void;
}

function SourceOptions({ device, source, named, onChange }: SourceOptionsProps) {
  const id = useId();
  return (
    <fieldset className="space-y-3">
      <legend className={named ? "mb-2 text-label font-medium" : "sr-only"}>{device.name}</legend>
      {device.channels > 1 && (
        <div className="flex items-center justify-between gap-4">
          <div className="text-label">
            Record each channel separately
            <p className="text-caption text-muted">For a device with several microphones plugged in.</p>
          </div>
          <Switch
            label={`Record each channel of ${device.name} separately`}
            checked={source.separateChannels}
            // Several channels cannot belong to one named person.
            onChange={(separateChannels) =>
              onChange({ separateChannels, participant: separateChannels ? null : source.participant })
            }
          />
        </div>
      )}
      {!source.separateChannels && (
        <div>
          <label htmlFor={id} className="text-label">
            Participant name (optional)
          </label>
          <DraftInput
            id={id}
            className="mt-1.5"
            value={source.participant ?? ""}
            onCommit={(name) => onChange({ participant: name.trim() || null })}
          />
          <p className="mt-1 text-caption text-muted">
            Only if one person uses this microphone alone.
          </p>
        </div>
      )}
    </fieldset>
  );
}
