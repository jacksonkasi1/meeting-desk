import { Confirm } from "@/components/ui/confirm";
import { api } from "@/services/api";
import type { Meeting } from "@/types";

interface DeleteMeetingProps {
  meeting: Meeting;
  onDeleted?: () => void;
  onClose: () => void;
}

export function DeleteMeeting({ meeting, onDeleted, onClose }: DeleteMeetingProps) {
  const remove = async () => {
    await api.deleteMeeting(meeting.id);
    onDeleted?.();
  };
  return (
    <Confirm
      title={`Delete “${meeting.title}”?`}
      confirmLabel="Delete"
      onConfirm={remove}
      onClose={onClose}
    >
      <p>The transcript and any remaining audio are deleted from this Mac. You can't undo this.</p>
    </Confirm>
  );
}
