import { COLUMN } from "@/components/page";
import { cn } from "@/lib/cn";
import { clock } from "@/lib/format";
import type { RecordingStatus } from "@/types";
import { RecordingControls } from "./recording-controls";
import { TrackMeters } from "./track-meters";
import { Waveform } from "./waveform";

interface RecordingBarProps {
  status: RecordingStatus;
  /** Off while the sound already fills the screen above. */
  sound: boolean;
}

/** The time, the sound and the two buttons, always in the same place. */
export function RecordingBar({ status, sound }: RecordingBarProps) {
  return (
    <footer className="gutter shrink-0 overflow-hidden bg-subtle">
      <div className={cn(COLUMN, "py-4")}>
        <TrackMeters levels={status.levels} />
        <div className="flex items-center justify-between gap-6">
          <p
            role="timer"
            aria-label="Elapsed time"
            className={cn("text-timer tabular-nums", status.phase !== "recording" && "text-muted")}
          >
            {clock(status.elapsedMs)}
          </p>
          {sound && <Waveform className="h-10 min-w-0 flex-1" />}
          <RecordingControls phase={status.phase} />
        </div>
      </div>
    </footer>
  );
}
