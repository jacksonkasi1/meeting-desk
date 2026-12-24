import { Confirm } from "@/components/ui/confirm";
import { useAttachedCount } from "@/hooks/use-attached-notes";
import { plural } from "@/lib/format";
import { canDelete } from "@/lib/labels";
import { moveToTrash } from "@/stores/trash";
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
    await moveToTrash(meetings);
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
          ? "They go to the Trash for 30 days, and you can restore them from there. After that they are deleted for good."
          : "It goes to the Trash for 30 days, and you can restore it from there. After that it is deleted for good."}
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
