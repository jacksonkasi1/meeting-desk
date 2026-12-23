import { Pause, Play, Square } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useAction } from "@/hooks/use-action";
import { api } from "@/services/api";
import { go, useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import type { RecordingPhase } from "@/types";

export function RecordingControls({ phase }: { phase: RecordingPhase }) {
  const { busy, run } = useAction();
  const locked = busy || phase === "stopping";
  const stop = async () => {
    const meeting = await api.stopRecording();
    useRecording.getState().apply(null);
    if (useNav.getState().route.name === "recording") go({ name: "transcript", id: meeting.id });
  };
  const paused = phase === "paused";
  return (
    <div className="flex shrink-0 gap-2">
      <Button
        disabled={locked}
        onClick={() => void run(paused ? api.resumeRecording : api.pauseRecording)}
        className="h-10 w-28"
      >
        {paused ? <Play /> : <Pause />} {paused ? "Resume" : "Pause"}
      </Button>
      <Button
        variant="danger"
        disabled={locked}
        onClick={() => void run(stop)}
        className="h-10 w-42"
      >
        <Square fill="currentColor" className="size-3!" />{" "}
        {phase === "stopping" ? "Saving…" : "Stop Recording"}
      </Button>
    </div>
  );
}
