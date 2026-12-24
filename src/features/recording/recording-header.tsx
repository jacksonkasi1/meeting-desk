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
    <header className="pt-4 pb-1.5">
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
        className="mt-1 mb-0.5"
      />
      <div className="flex min-h-8 flex-wrap items-center gap-x-2 text-label text-muted">
        <MeetingFacts
          meeting={{ id: status.meetingId, title: status.title, folderId }}
          facts={[dateTime(meeting?.createdAtMs ?? startedAt)]}
        />
        {explanation && (
          <>
            <span aria-hidden className="hidden text-muted/50 @xl:inline">·</span>
            <p role="status" className="min-w-0">{explanation}</p>
          </>
        )}
      </div>
      <RecordingNotes status={status} onChangeMicrophone={() => setChanging(true)} />
    </header>
  );
}
