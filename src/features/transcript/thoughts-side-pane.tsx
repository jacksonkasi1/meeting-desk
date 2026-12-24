import { NotesPage } from "@/features/notes/notes-page";

/** Shown beside Transcript or Summary when side-by-side mode is active on a wide page. */
export function ThoughtsSidePane({ meetingId }: { meetingId: string }) {
  return (
    <section
      aria-label="My thoughts"
      className="@container flex min-h-0 w-7/16 shrink-0 flex-col border-l border-line"
    >
      <h2 className="shrink-0 px-6 pt-4 pb-1 text-label font-medium text-muted">My thoughts</h2>
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-6">
        <NotesPage meetingId={meetingId} className="flex-1 pb-6" />
      </div>
    </section>
  );
}
