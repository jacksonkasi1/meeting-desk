import { cn } from "@/lib/cn";
import type { CallNotice, FloatPlace, FloatRecording } from "@/types";

interface PillProps {
  place: FloatPlace;
  recording: FloatRecording | null;
  /** A call that could be recorded. */
  call: CallNotice | null;
}

/** At rest: a thin pill along the edge. A red dot means that a meeting is recorded, a violet one that a call could be. */
export function Pill({ place, recording, call }: PillProps) {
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
      {!recording && call && <span className="size-1 rounded-full bg-float-accent" />}
    </div>
  );
}

function RecordingDot({ paused }: { paused: boolean }) {
  return <span className={cn("size-1 rounded-full", paused ? "bg-float-muted" : "bg-float-danger")} />;
}
