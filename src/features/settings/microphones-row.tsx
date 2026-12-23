import { useState } from "react";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { Row } from "@/components/ui/rows";
import { MicrophoneList } from "@/features/recording/microphone-list";
import { PermissionNote } from "@/features/recording/permission-note";
import { toggleSource } from "@/lib/sources";
import type { Devices } from "@/features/recording/use-devices";
import { useMicTest } from "@/features/recording/use-mic-test";
import { useRecording } from "@/stores/recording";
import type { TrackSource } from "@/types";

interface MicrophonesRowProps {
  input: Devices;
  /** The chosen microphones that are connected. */
  sources: TrackSource[];
  onChange: (sources: TrackSource[]) => void;
}

export function MicrophonesRow({ input, sources, onChange }: MicrophonesRowProps) {
  const { permission, devices, error, requestPermission } = input;
  const [wanted, setWanted] = useState(false);
  const recording = useRecording((s) => s.status !== null);
  const testing = wanted && !recording;
  const test = useMicTest(sources, testing && permission === "granted");
  const problem = error ?? test.error;

  return (
    <Row
      title="Microphones"
      description={recording && "You can test them when you're not recording."}
      below={
        <div className="space-y-3">
          {permission && permission !== "granted" && (
            <PermissionNote
              access="microphone"
              permission={permission}
              onRequest={() => void requestPermission()}
            />
          )}
          {devices && (
            <MicrophoneList
              devices={devices}
              sources={sources}
              test={test}
              onToggle={(deviceId) => onChange(toggleSource(sources, deviceId))}
            />
          )}
          {problem && <ErrorNote error={problem} />}
        </div>
      }
    >
      <Button
        size="sm"
        disabled={recording || sources.length === 0}
        onClick={() => setWanted(!testing)}
      >
        {testing ? "Stop Test" : "Test Microphones"}
      </Button>
    </Row>
  );
}
