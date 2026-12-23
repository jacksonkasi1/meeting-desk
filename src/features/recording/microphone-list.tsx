import { Mic } from "lucide-react";
import { useId } from "react";
import { LevelMeter } from "@/components/level-meter";
import { Card } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Note } from "@/components/ui/note";
import type { InputDevice, TrackLevel, TrackSource } from "@/types";
import type { MicTest } from "./use-mic-test";

interface MicrophoneListProps {
  devices: InputDevice[];
  sources: TrackSource[];
  /** What each source picks up, by its position in `sources`. */
  test: Pick<MicTest, "levels" | "silent">;
  onToggle: (deviceId: string) => void;
}

export function MicrophoneList({ devices, sources, test, onToggle }: MicrophoneListProps) {
  const [first] = devices;
  if (!first) {
    return <Note tone="warn">No microphone is connected. Connect one to continue.</Note>;
  }
  const indexOf = (device: InputDevice) => sources.findIndex((s) => s.deviceId === device.id);
  const quiet = devices.filter((device) => test.silent[indexOf(device)]);
  // With nothing to choose between, there is no choice to show.
  const only = devices.length === 1 && indexOf(first) === 0;
  return (
    <div className="space-y-2">
      {only ? (
        <Card className="@container">
          <div className="flex h-12 items-center gap-3 px-4">
            <Mic aria-hidden className="size-4.5 shrink-0 text-muted" />
            <span className="min-w-0 flex-1 truncate">{first.name}</span>
            <LevelMeter label={first.name} level={test.levels[0]} className="w-16 shrink-0 @md:w-32" />
          </div>
        </Card>
      ) : (
        <Card className="@container max-h-48 overflow-y-auto">
          <ul className="divide-y divide-line px-4">
            {devices.map((device) => (
              <MicrophoneRow
                key={device.id}
                device={device}
                selected={indexOf(device) >= 0}
                level={test.levels[indexOf(device)]}
                onToggle={() => onToggle(device.id)}
              />
            ))}
          </ul>
        </Card>
      )}
      {quiet.length > 0 && (
        <Note tone="warn" role="status">
          No sound from {quiet.map((d) => d.name).join(" or ")}. Check that it isn't muted.
        </Note>
      )}
    </div>
  );
}

interface MicrophoneRowProps {
  device: InputDevice;
  selected: boolean;
  level?: TrackLevel;
  onToggle: () => void;
}

function MicrophoneRow({ device, selected, level, onToggle }: MicrophoneRowProps) {
  const id = useId();
  return (
    <li className="flex h-12 items-center">
      <Checkbox id={id} checked={selected} onChange={onToggle} />
      <label htmlFor={id} className="flex h-full min-w-0 flex-1 items-center gap-2 pl-3">
        <span className="truncate">{device.name}</span>
        {device.isDefault && <span className="shrink-0 text-caption text-muted">Default</span>}
      </label>
      {selected && <LevelMeter label={device.name} level={level} className="ml-3 w-16 shrink-0 @md:w-32" />}
    </li>
  );
}
