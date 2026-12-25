import { memo } from "react";
import { READING } from "@/components/page";
import { AskBar } from "@/features/assistant/ask-bar";
import { cn } from "@/lib/cn";
import type { SteadyStatus } from "@/stores/recording";
import { RecordingControls } from "./recording-controls";

/** Pause and Stop, and a question beside them, below the words and never over them. Memoised as the header is. */
export const RecordingBar = memo(function RecordingBar({ status }: { status: SteadyStatus }) {
  return (
    <AskBar column={READING}>
      <div
        className={cn(
          "flex min-w-0 items-center gap-2 transition-opacity duration-150",
          status.phase === "stopping" && "opacity-75",
        )}
      >
        <RecordingControls status={status} />
      </div>
    </AskBar>
  );
});
