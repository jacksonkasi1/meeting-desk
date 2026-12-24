import { READING } from "@/components/page";
import { AskBar, PILL } from "@/features/assistant/ask-bar";
import { cn } from "@/lib/cn";
import type { RecordingStatus } from "@/types";
import { RecordingControls } from "./recording-controls";

/** Pause and Stop, and a question beside them, below the words and never over them. */
export function RecordingBar({ status }: { status: RecordingStatus }) {
  return (
    <AskBar suggestion="What did I miss?" column={READING}>
      <div
        className={cn(
          PILL,
          "flex shrink-0 animate-rise-in items-center gap-2 px-2 transition-opacity duration-150",
          status.phase === "stopping" && "opacity-75",
        )}
      >
        <RecordingControls status={status} />
      </div>
    </AskBar>
  );
}
