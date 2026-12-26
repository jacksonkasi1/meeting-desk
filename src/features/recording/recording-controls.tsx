import { Mic, MicOff, Pause, Play, Square } from "lucide-react";
import { useCallback } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { useAction } from "@/hooks/use-action";
import { useOptionCommand } from "@/hooks/use-option-command";
import { api } from "@/services/api";
import { go, useNav } from "@/stores/nav";
import { type SteadyStatus, useRecording } from "@/stores/recording";
import { muteLabel, useMute } from "./use-mute";
import { SoundBars } from "./sound-bars";

/** Time, level, the microphone on or muted, Pause and Stop, wherever a recording is shown. */
export function RecordingControls({ status }: { status: SteadyStatus }) {
  const { busy, run } = useAction();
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
  const { muted, toggleMute } = useMute(status);

  return (
    <>
      <SoundBars phase={phase} />
      <IconButton
        label={muteLabel(muted)}
        aria-pressed={muted}
        disabled={stopping}
        onClick={toggleMute}
        className="size-8 shrink-0 rounded-full aria-pressed:bg-warn-soft aria-pressed:text-warn-text"
      >
        {muted ? <MicOff /> : <Mic />}
      </IconButton>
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
    </>
  );
}
