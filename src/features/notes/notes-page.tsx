import { memo } from "react";
import { AttachedNotes } from "./attached-notes";
import { TextPage } from "./text-page";

interface NotesPageProps {
  meetingId: string;
  className?: string;
}

/** My thoughts. Memoised: the recording around it updates ten times a second. */
export const NotesPage = memo(function NotesPage({ meetingId, className }: NotesPageProps) {
  return (
    <TextPage textKey={meetingId} className={className}>
      <AttachedNotes meetingId={meetingId} />
    </TextPage>
  );
});
