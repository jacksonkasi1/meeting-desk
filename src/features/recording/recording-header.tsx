import { useRef, useState } from "react";
import { BackToMeetings } from "@/components/back-to-meetings";
import { EditableTitle, type TitleHandle } from "@/components/editable-title";
import { AssistantButton } from "@/features/assistant/assistant-button";
import { MeetingFacts } from "@/features/transcript/meeting-facts";
import { dateTime } from "@/lib/format";
import { api } from "@/services/api";
import { useLibrary } from "@/stores/library";
import { attempt } from "@/stores/toasts";
import type { RecordingStatus } from "@/types";
import { MicControl } from "./mic-control";
import { RecordingMenu } from "./recording-menu";
import { RecordingNotes } from "./recording-notes";

interface RecordingHeaderProps {
  status: RecordingStatus;
  /** Quiet status note when paused, falling behind, or waiting for speakers. */
  explanation: string;
}

export function RecordingHeader({ status, explanation }: RecordingHeaderProps) {
  const [changing, setChanging] = useState(false);
  const [startedAt] = useState(() => Date.now());
  const title = useRef<TitleHandle>(null);
  const meeting = useLibrary((s) => s.meetings?.find((m) => m.id === status.meetingId));
  const folderId = meeting?.folderId ?? null;

  return (
    <header className="pt-5 pb-3">
      <div className="flex h-9 items-center justify-between gap-3">
        <BackToMeetings />
        <div className="flex shrink-0 items-center gap-0.5">
          <MicControl status={status} open={changing} onOpenChange={setChanging} />
          <AssistantButton />
          <RecordingMenu
            meetingId={status.meetingId}
            title={status.title}
            folderId={folderId}
            onRename={() => title.current?.edit()}
          />
        </div>
      </div>
      <EditableTitle
        ref={title}
        value={status.title}
        onSave={(next) => attempt(() => api.renameMeeting(status.meetingId, next))}
        className="mt-3 mb-1"
      />
      <div className="flex min-h-8 flex-wrap items-center gap-x-2 gap-y-1.5 text-label text-muted">
        <MeetingFacts
          meeting={{ id: status.meetingId, title: status.title, folderId }}
          facts={[dateTime(meeting?.createdAtMs ?? startedAt)]}
        />
        {explanation && (
          <p role="status" className="min-w-0 text-caption">{explanation}</p>
        )}
      </div>
      <RecordingNotes status={status} onChangeMicrophone={() => setChanging(true)} />
    </header>
  );
}
