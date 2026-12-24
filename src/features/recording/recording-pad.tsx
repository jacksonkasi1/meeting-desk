import { NotesPage } from "@/features/notes/notes-page";

/** Room to write beside the words. The same notes as in the finished meeting. */
export function RecordingPad({ meetingId }: { meetingId: string }) {
  return (
    <section aria-label="My notes" className="flex w-9/20 shrink-0 flex-col pb-4">
      <h2 aria-hidden className="pt-3 pb-1 text-label font-medium text-muted">
        My notes
      </h2>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <NotesPage meetingId={meetingId} />
      </div>
    </section>
  );
}
