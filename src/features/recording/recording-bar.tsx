import { Pause, Play, Square } from "lucide-react";
import { useCallback } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { useAction } from "@/hooks/use-action";
import { useOptionCommand } from "@/hooks/use-option-command";
import { cn } from "@/lib/cn";
import { api } from "@/services/api";
import { useAssistant } from "@/stores/assistant";
import { go, useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import type { RecordingStatus } from "@/types";
import { BarAsk } from "./bar-ask";
import { SoundBars } from "./sound-bars";

/** One compact floating row centred at the bottom of the recording workspace. */
export function RecordingBar({ status }: { status: RecordingStatus }) {
  const { busy, run } = useAction();
  const assistantOpen = useAssistant((s) => s.open);
  const { phase } = status;
  const paused = phase === "paused";
  const stopping = phase === "stopping";
  const locked = busy || stopping;

  const stop = async () => {
    const meeting = await api.stopRecording();
    useRecording.getState().apply(null);
    if (useNav.getState().route.name === "recording") go({ name: "transcript", id: meeting.id });
  };

  const togglePause = useCallback(
    () => void run(paused ? api.resumeRecording : api.pauseRecording),
    [run, paused],
  );
  useOptionCommand("P", !locked, togglePause);

  return (
    <footer data-bottom-bar className="pointer-events-none absolute inset-x-0 bottom-3 z-20 flex justify-center px-3">
      <div
        className={cn(
          "pointer-events-auto flex h-12 max-h-recording-bar items-center gap-2 rounded-panel bg-raised px-2 shadow-pop animate-rise-in transition-opacity duration-150",
          assistantOpen ? "w-fit" : "w-fit max-w-talk @2xl:w-full",
          stopping && "opacity-75",
        )}
      >
        <SoundBars elapsedMs={status.elapsedMs} phase={phase} />
        <IconButton
          label={paused ? "Resume" : "Pause"}
          shortcut="⌥⌘P"
          disabled={locked}
          onClick={togglePause}
          className="size-8 shrink-0 rounded-full"
        >
          {paused ? <Play /> : <Pause />}
        </IconButton>
        <Button
          variant="danger"
          disabled={locked}
          aria-label={stopping ? "Saving…" : "Stop Recording"}
          onClick={() => void run(stop)}
          className="h-8 shrink-0 rounded-full px-3"
        >
          <Square fill="currentColor" className="size-3!" />
          {stopping ? "Saving…" : "Stop"}
        </Button>
        <BarAsk />
      </div>
    </footer>
  );
}
