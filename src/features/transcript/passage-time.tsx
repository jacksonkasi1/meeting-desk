import { clock } from "@/lib/format";

/** When something was said, counted from the start of the meeting. */
export function PassageTime({ ms }: { ms: number }) {
  return <time className="shrink-0 text-caption text-muted tabular-nums">{clock(ms)}</time>;
}
