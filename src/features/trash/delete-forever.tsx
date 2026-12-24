import { Confirm } from "@/components/ui/confirm";
import { plural } from "@/lib/format";
import { api } from "@/services/api";
import type { TrashedMeeting } from "@/types";

interface DeleteForeverProps {
  items: TrashedMeeting[];
  /** The whole Trash, and not one meeting of it. */
  all: boolean;
  onClose: () => void;
}

/** Asked every time, because nothing brings these back. */
export function DeleteForever({ items, all, onClose }: DeleteForeverProps) {
  const [first] = items;
  if (!first) return null;
  const what = all ? plural(items.length, "meeting") : `“${first.meeting.title}”`;
  return (
    <Confirm
      title={`Delete ${what} forever?`}
      confirmLabel={all ? "Empty Trash" : "Delete Forever"}
      onConfirm={() => api.deleteTrashed(items.map(({ meeting }) => meeting.id))}
      onClose={onClose}
    >
      <p>
        {items.length > 1 ? "Their audio, transcripts and notes are" : "Its audio, transcript and notes are"}{" "}
        deleted from this Mac. You can't undo this. Quick notes are kept.
      </p>
    </Confirm>
  );
}
