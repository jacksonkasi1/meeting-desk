import { memo, useRef, useState } from "react";
import { EditableTitle, type TitleHandle } from "@/components/editable-title";
import { OnlineVoice } from "@/components/online-voice";
import { PageTools } from "@/components/page-tools";
import { MeetingFacts } from "@/features/transcript/meeting-facts";
import { dateTime } from "@/lib/format";
import { api } from "@/services/api";
import { useLibrary } from "@/stores/library";
import type { SteadyStatus } from "@/stores/recording";
import { attempt } from "@/stores/toasts";
import { MicControl } from "./mic-control";
import { RecordingMenu } from "./recording-menu";
import { RecordingNotes } from "./recording-notes";

interface RecordingHeaderProps {
  status: SteadyStatus;
  /** Quiet status note when paused, falling behind, or waiting for speakers. */
  explanation: string;
}

/** Memoised: the screen around it is drawn with every word that is heard. */
export const RecordingHeader = memo(function RecordingHeader({ status, explanation }: RecordingHeaderProps) {
  const [changing, setChanging] = useState(false);
  const [startedAt] = useState(() => Date.now());
  const title = useRef<TitleHandle>(null);
  const meeting = useLibrary((s) => s.meetings?.find((m) => m.id === status.meetingId));
  const folderId = meeting?.folderId ?? null;

  return (
    <header className="pt-6 pb-2">
      <PageTools>
        <MicControl status={status} open={changing} onOpenChange={setChanging} />
        <RecordingMenu
          meetingId={status.meetingId}
          title={status.title}
          folderId={folderId}
          onRename={() => title.current?.edit()}
        />
      </PageTools>
      <EditableTitle
        ref={title}
        value={status.title}
        onSave={(next) => attempt(() => api.renameMeeting(status.meetingId, next))}
        className="mb-1.5"
      />
      <div className="flex min-h-8 flex-wrap items-center gap-x-2 gap-y-1.5 text-label text-muted">
        <MeetingFacts
          meeting={{ id: status.meetingId, title: status.title, folderId }}
          facts={[dateTime(meeting?.createdAtMs ?? startedAt)]}
        />
        <OnlineVoice />
        {explanation && (
          <p role="status" className="min-w-0 text-caption">{explanation}</p>
        )}
      </div>
      <RecordingNotes status={status} onChangeMicrophone={() => setChanging(true)} />
    </header>
  );
});
