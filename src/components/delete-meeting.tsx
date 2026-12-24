import { Confirm } from "@/components/ui/confirm";
import { useAttachedCount } from "@/hooks/use-attached-notes";
import { plural } from "@/lib/format";
import { canDelete } from "@/lib/labels";
import { api } from "@/services/api";
import type { Meeting } from "@/types";

interface DeleteMeetingsProps {
  meetings: Meeting[];
  onDeleted?: () => void;
  onClose: () => void;
}

/** One question, however many there are. */
export function DeleteMeetings({ meetings, onDeleted, onClose }: DeleteMeetingsProps) {
  const [first] = meetings;
  const attached = useAttachedCount(meetings);
  const several = meetings.length > 1;
  const recording = meetings.some((meeting) => !canDelete(meeting));
  if (!first) return null;
  const remove = async () => {
    // Those already gone leave the list, so trying again goes on with the rest.
    for (const meeting of meetings.filter(canDelete)) await api.deleteMeeting(meeting.id);
    onDeleted?.();
  };
  return (
    <Confirm
      title={several ? `Delete ${plural(meetings.filter(canDelete).length, "meeting")}?` : `Delete “${first.title}”?`}
      confirmLabel={several ? "Delete Meetings" : "Delete Meeting"}
      onConfirm={remove}
      onClose={onClose}
    >
      <p>
        {several
          ? "Their transcripts, notes and any remaining audio are deleted from this Mac. You can't undo this."
          : "The transcript, your notes and any remaining audio are deleted from this Mac. You can't undo this."}
      </p>
      {attached > 0 && (
        <p>
          {attached === 1 ? "The quick note" : `The ${attached} quick notes`} added to{" "}
          {several ? "them" : "it"} {attached === 1 ? "is" : "are"} kept in Quick Notes.
        </p>
      )}
      {several && recording && <p>The meeting that is being recorded is kept.</p>}
    </Confirm>
  );
}

interface DeleteMeetingProps extends Omit<DeleteMeetingsProps, "meetings"> {
  meeting: Meeting;
}

export const DeleteMeeting = ({ meeting, ...props }: DeleteMeetingProps) => (
  <DeleteMeetings meetings={[meeting]} {...props} />
);
