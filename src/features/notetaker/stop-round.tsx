import { Square } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { useAction } from "@/hooks/use-action";
import { api } from "@/services/api";
import { go, useNav } from "@/stores/nav";
import { type SteadyStatus, useRecording } from "@/stores/recording";

/** Stop beside the field, in reach while the chat is open. It does what Stop in the header does. */
export function StopRound({ status }: { status: SteadyStatus }) {
  const { busy, run } = useAction();
  const stopping = status.phase === "stopping";
  const stop = async () => {
    const meeting = await api.stopRecording();
    useRecording.getState().apply(null);
    if (useNav.getState().route.name === "recording") go({ name: "transcript", id: meeting.id });
  };
  return (
    <IconButton
      label={stopping ? "Saving the recording…" : "Stop the recording"}
      variant="secondary"
      side="top"
      disabled={busy || stopping}
      onClick={() => void run(stop)}
      className="shrink-0 rounded-full text-danger [&_svg]:size-3.5"
    >
      <Square fill="currentColor" />
    </IconButton>
  );
}
