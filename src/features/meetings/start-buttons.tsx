import { FileUp, Mic } from "lucide-react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { Tooltip } from "@/components/ui/tooltip";
import { chooseAudio } from "@/features/import/receive";
import { startRecording } from "@/stores/nav";
import { useRecording } from "@/stores/recording";

/** With the names while there is nothing else on the screen. */
export function StartButtons({ named }: { named?: boolean }) {
  const recording = useRecording((s) => s.status !== null);
  const add = () => void chooseAudio();
  return (
    <>
      {named ? (
        <Button onClick={add}>
          <FileUp /> Import Audio
        </Button>
      ) : (
        <IconButton label="Import Audio" shortcut="⌘O" onClick={add} className="size-titlebar">
          <FileUp />
        </IconButton>
      )}
      <Tooltip content={recording ? "Go to Recording" : "Start Recording"} shortcut="⌘N">
        <Button variant="primary" size={named ? "md" : "sm"} onClick={startRecording}>
          <Mic /> {recording ? "Go to Recording" : "Start Recording"}
        </Button>
      </Tooltip>
    </>
  );
}
