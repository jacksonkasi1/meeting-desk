import { clock } from "@/lib/format";
import { useRecording } from "@/stores/recording";

const BARS = 5;

/**
 * The sound that is heard and how long it has been recorded. Only this reads
 * what changes ten times a second, so nothing around it is drawn as often.
 */
export function RecorderTime({ paused }: { paused: boolean }) {
  // Rounded to seconds: ten updates a second, one text a second.
  const time = useRecording((s) => clock(s.status?.elapsedMs ?? 0));
  return (
    <>
      {!paused && <Bars />}
      <span
        role="timer"
        aria-label="Elapsed time"
        // As wide as its figures, so nothing beside it moves while it counts.
        style={{ minWidth: `${time.length}ch` }}
        className="text-center tabular-nums"
      >
        {time}
      </span>
    </>
  );
}

function Bars() {
  // The newest sample changes with every measurement; the others are read with it.
  useRecording((s) => s.status?.elapsedMs);
  const { values } = useRecording.getState().history;
  return (
    <span aria-hidden className="flex h-3.5 items-center gap-0.5">
      {Array.from({ length: BARS }, (_, index) => {
        const value = values[values.length - BARS + index] ?? 0;
        return (
          <span
            key={index}
            className="w-0.5 rounded-full bg-current transition-[height] duration-100"
            style={{ height: `${Math.max(22, Math.round(value * 100))}%` }}
          />
        );
      })}
    </span>
  );
}
