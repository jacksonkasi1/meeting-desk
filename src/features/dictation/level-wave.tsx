import { useLevel } from "./use-level";

/** The level of the microphone. `ready` once the first sound has arrived. */
export function LevelWave({ ready }: { ready: boolean }) {
  const bars = useLevel();
  return (
    <>
      <div aria-hidden data-ready={ready || undefined} className="dictation-wave">
        {bars.map((height, i) => (
          <i key={i} style={ready ? { height: `${height}%` } : undefined} />
        ))}
      </div>
      <span aria-hidden className="dictation-still text-caption text-float-muted">
        {ready ? "Listening" : "Starting…"}
      </span>
    </>
  );
}
