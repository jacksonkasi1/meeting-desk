import { cn } from "@/lib/cn";
import type { FloatPlace, FloatRecording } from "@/types";

interface PillProps {
  place: FloatPlace;
  recording: FloatRecording | null;
}

/** At rest: a thin pill along the edge. The red dot means that a meeting is recorded. */
export function Pill({ place, recording }: PillProps) {
  return (
    <div
      role="img"
      aria-label={recording ? "Meeting Desk, recording a meeting" : "Meeting Desk"}
      data-point="rest"
      className={cn(
        "flex items-center justify-center rounded-full border border-float-line bg-float animate-fade-in",
        place === "bottom" ? "h-float-rest-thin w-float-rest" : "h-float-rest w-float-rest-thin",
      )}
    >
      {recording && <RecordingDot paused={recording.phase === "paused"} />}
    </div>
  );
}

function RecordingDot({ paused }: { paused: boolean }) {
  return <span className={cn("size-1 rounded-full", paused ? "bg-float-muted" : "bg-float-danger")} />;
}
