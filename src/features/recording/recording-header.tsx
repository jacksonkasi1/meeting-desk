import { LockKeyhole } from "lucide-react";
import { useState } from "react";
import { EditableTitle } from "@/components/editable-title";
import { cn } from "@/lib/cn";
import { PHASE_LABEL } from "@/lib/labels";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { RecordingPhase, RecordingStatus } from "@/types";
import { RecordingNotes } from "./recording-notes";
import { RecordingSetup } from "./recording-setup";

interface RecordingHeaderProps {
  status: RecordingStatus;
  /** One line in a fixed place, so a change of state moves nothing. */
  explanation: string;
}

export function RecordingHeader({ status, explanation }: RecordingHeaderProps) {
  const [changing, setChanging] = useState(false);
  return (
    <header className="pt-10 pb-4">
      <div className="flex items-center justify-between gap-6">
        <EditableTitle
          value={status.title}
          onSave={(title) => attempt(() => api.renameMeeting(status.meetingId, title))}
          className="flex-1"
        />
        <span className="flex shrink-0 items-center gap-1.5 text-caption text-muted">
          <LockKeyhole aria-hidden className="size-3.5" /> Encrypted on this Mac
        </span>
      </div>
      <div className="mt-2 flex items-center gap-3 text-label text-muted">
        <PhaseLabel phase={status.phase} />
        <p role="status" className="min-w-0 flex-1">
          {explanation}
        </p>
        <RecordingSetup status={status} open={changing} onOpenChange={setChanging} />
      </div>
      <RecordingNotes status={status} onChangeMicrophone={() => setChanging(true)} />
    </header>
  );
}

function PhaseLabel({ phase }: { phase: RecordingPhase }) {
  const recording = phase === "recording";
  return (
    <span
      role="status"
      className={cn(
        "flex h-7 shrink-0 items-center gap-2 rounded-full px-3 font-medium",
        recording ? "bg-danger-soft text-danger-text" : "bg-button text-ink",
      )}
    >
      <span
        aria-hidden
        className={cn("size-2 rounded-full", recording ? "animate-pulse bg-danger" : "bg-line-strong")}
      />
      {PHASE_LABEL[phase]}
    </span>
  );
}
