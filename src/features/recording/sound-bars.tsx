import { cn } from "@/lib/cn";
import { clock } from "@/lib/format";
import { useRecording } from "@/stores/recording";
import type { RecordingPhase } from "@/types";

const BAR_COUNT = 5;

/** Small red dot, elapsed time in tabular figures, and five measured level bars. */
export function SoundBars({ phase }: { phase: RecordingPhase }) {
  const recording = phase === "recording";
  // Read here, ten times a second, so that what is around it is not drawn as often.
  // A primitive, so Zustand never sees a fresh array snapshot each tick.
  const elapsedMs = useRecording((s) => s.status?.elapsedMs ?? 0);
  const values = useRecording.getState().history.values;
  const samples = Array.from(
    { length: BAR_COUNT },
    (_, i) => values[values.length - BAR_COUNT + i] ?? 0,
  );

  return (
    <div className="flex shrink-0 items-center gap-2 pr-1 pl-1.5">
      <span
        aria-hidden
        className={cn(
          "size-2 shrink-0 rounded-full",
          recording ? "bg-danger" : "bg-line-strong",
        )}
      />
      <p
        role="timer"
        aria-label="Elapsed time"
        className={cn(
          "min-w-9 text-label font-medium tabular-nums",
          !recording && "text-muted",
        )}
      >
        {clock(elapsedMs)}
      </p>
      <span aria-hidden className="flex h-4 items-center gap-0.5">
        {samples.map((value, index) => {
          const height = recording ? Math.max(20, Math.round(value * 100)) : 20;
          return (
            <span
              key={index}
              className={cn(
                "w-0.5 rounded-full transition-[height] duration-100",
                recording ? "bg-accent" : "bg-line-strong",
              )}
              style={{ height: `${height}%` }}
            />
          );
        })}
      </span>
    </div>
  );
}
