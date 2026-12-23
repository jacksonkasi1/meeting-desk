import { cn } from "@/lib/cn";
import type { Speaker } from "@/types";

const PALETTE_SIZE = 10;

export const UNKNOWN = "unknown";
export const UNKNOWN_LABEL = "Unknown speaker";

export const speakerColor = (speaker: Speaker): string =>
  `var(--speaker-${speaker.color % PALETTE_SIZE})`;

/** A filled dot, or a hollow one when nobody could be identified. */
export function SpeakerDot({ speaker, className }: { speaker: Speaker | null; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn(
        "size-2 shrink-0 rounded-full",
        !speaker && "border border-line-strong",
        className,
      )}
      style={speaker ? { background: speakerColor(speaker) } : undefined}
    />
  );
}
