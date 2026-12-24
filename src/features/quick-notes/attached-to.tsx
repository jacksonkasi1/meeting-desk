import { AudioLines } from "lucide-react";
import { useEffect } from "react";
import { Button } from "@/components/ui/button";
import { useLibrary } from "@/stores/library";
import { goToMeeting } from "@/stores/nav";
import { useQuickNotes } from "@/stores/quick-notes";

/** Which meeting the note was added to, and the way there. Usually nothing. */
export function AttachedTo({ noteId }: { noteId: string }) {
  const meetingId = useQuickNotes((s) => s.notes?.find((note) => note.id === noteId)?.meetingId ?? null);
  const title = useLibrary((s) => s.meetings?.find((meeting) => meeting.id === meetingId)?.title);
  useEffect(() => {
    if (meetingId) void useLibrary.getState().load();
  }, [meetingId]);
  if (!meetingId || !title) return null;
  return (
    <Button
      variant="ghost"
      size="sm"
      onClick={() => goToMeeting(meetingId)}
      className="mb-2 -ml-2 max-w-full self-start font-normal"
    >
      <AudioLines aria-hidden /> <span className="truncate">{title}</span>
    </Button>
  );
}
