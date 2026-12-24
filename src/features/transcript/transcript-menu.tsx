import { Ellipsis, FolderOpen } from "lucide-react";
import { useState } from "react";
import { DeleteMeeting } from "@/components/delete-meeting";
import { ActionMenu } from "@/components/ui/action-menu";
import { Confirm } from "@/components/ui/confirm";
import { IconButton } from "@/components/ui/icon-button";
import { NewFolder } from "@/features/folders/new-folder";
import { meetingActions } from "@/features/meetings/meeting-actions";
import { isOpen } from "@/lib/labels";
import { api } from "@/services/api";
import { useMeetingJob } from "@/stores/jobs";
import { go } from "@/stores/nav";
import { attempt } from "@/stores/toasts";
import type { Meeting } from "@/types";
import type { HeaderTools } from "./header-tools";

type Asking = "again" | "folder" | "delete" | null;

const HAS_TRANSCRIPT = ["ready", "needs_review", "completed"];

interface TranscriptMenuProps {
  meeting: Meeting;
  tools: Pick<HeaderTools, "onHistory" | "onEditSpeakers"> | null;
  /** The title itself becomes the field. */
  onRename: () => void;
}

export function TranscriptMenu({ meeting, tools, onRename }: TranscriptMenuProps) {
  const [asking, setAsking] = useState<Asking>(null);
  const job = useMeetingJob(meeting.id);
  const close = () => setAsking(null);
  const canRepeat =
    meeting.audioState === "available" &&
    HAS_TRANSCRIPT.includes(meeting.status) &&
    !(job && isOpen(job));
  const groups = () => {
    const [first = [], second = [], third = [], ...rest] = meetingActions(meeting, {
      rename: onRename,
      editSpeakers: tools?.onEditSpeakers,
      history: tools?.onHistory,
      transcribeAgain: canRepeat ? () => setAsking("again") : undefined,
      newFolder: () => setAsking("folder"),
      remove: () => setAsking("delete"),
    });
    const inFinder = meeting.audioState === "available" && {
      id: "finder",
      label: "Show Recording in Finder",
      icon: <FolderOpen />,
      run: () => void attempt(() => api.revealMeetingAudio(meeting.id)),
    };
    return [first, second, [...third, inFinder], ...rest];
  };
  return (
    <>
      <ActionMenu
        groups={groups}
        trigger={
          <IconButton label="More actions">
            <Ellipsis />
          </IconButton>
        }
      />
      {asking === "again" && (
        <Confirm
          title="Transcribe this meeting again?"
          confirmLabel="Transcribe Again"
          tone="primary"
          onConfirm={() => api.transcribeAgain(meeting.id)}
          onClose={close}
        >
          <p>
            The new transcript uses the models you have chosen now. This one, with your edits and
            speaker names, stays in Version history.
          </p>
        </Confirm>
      )}
      {asking === "folder" && <NewFolder meetings={[meeting]} onClose={close} />}
      {asking === "delete" && (
        <DeleteMeeting meeting={meeting} onDeleted={() => go({ name: "meetings" })} onClose={close} />
      )}
    </>
  );
}
