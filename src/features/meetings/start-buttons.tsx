import { FileUp, Mic } from "lucide-react";
import { Button } from "@/components/ui/button";
import { chooseAudio } from "@/features/import/receive";
import { startRecording } from "@/stores/nav";
import { useOwnRecordButton } from "@/stores/record-offer";
import { useRecording } from "@/stores/recording";

/** The two ways to a first meeting, by name, while there is nothing else on the screen. */
export function StartButtons() {
  const recording = useRecording((s) => s.steady !== null);
  useOwnRecordButton();
  return (
    <>
      <Button onClick={() => void chooseAudio()}>
        <FileUp /> Import Audio
      </Button>
      <Button variant="primary" onClick={startRecording}>
        <Mic /> {recording ? "Go to Recording" : "Start Recording"}
      </Button>
    </>
  );
}
