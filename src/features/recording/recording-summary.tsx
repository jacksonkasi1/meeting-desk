import { NotebookPen } from "lucide-react";
import { EmptyState } from "@/components/empty-state";
import { Button } from "@/components/ui/button";
import { askAssistant } from "@/stores/assistant";

/** Summary tab while recording: explains when the full summary runs and lets the Assistant summarise so far. */
export function RecordingSummary() {
  return (
    <EmptyState
      icon={NotebookPen}
      title="Your summary is written after you stop"
      actions={
        <Button onClick={() => askAssistant("Summarise this meeting so far")}>
          Summarise so far
        </Button>
      }
    />
  );
}
