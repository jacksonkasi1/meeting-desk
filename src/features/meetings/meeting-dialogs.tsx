import { DeleteMeetings } from "@/components/delete-meeting";
import { Dialog } from "@/components/ui/dialog";
import { NewFolder } from "@/features/folders/new-folder";
import { dateTime } from "@/lib/format";
import { MeetingOverview } from "./meeting-overview";
import type { Asking } from "./use-meeting-list";

/** The questions a list of meetings asks. Renaming happens in the row itself. */
export function MeetingDialogs({ asking, onClose }: { asking: Asking | null; onClose: () => void }) {
  const [first] = asking?.meetings ?? [];
  if (!asking || !first) return null;
  switch (asking.kind) {
    case "rename":
      return null;
    case "details":
      return (
        <Dialog
          open
          onOpenChange={(open) => !open && onClose()}
          title={first.title}
          description={dateTime(first.createdAtMs)}
        >
          <MeetingOverview meeting={first} />
        </Dialog>
      );
    case "folder":
      return <NewFolder meetings={asking.meetings} onClose={onClose} />;
    case "delete":
      return <DeleteMeetings meetings={asking.meetings} onClose={onClose} />;
  }
}
