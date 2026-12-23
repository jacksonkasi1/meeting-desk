import { dateTime } from "@/lib/format";
import type { Meeting } from "@/types";
import { MeetingOverview } from "./meeting-overview";

/** Beside the list on a wide window. Its place is kept, so nothing jumps. */
export function OverviewPanel({ meeting }: { meeting: Meeting | undefined }) {
  return (
    <aside
      aria-label="Overview"
      className="hidden w-overview shrink-0 overflow-y-auto border-l border-line p-6 @4xl:block"
    >
      {meeting ? (
        <>
          <h2 className="text-heading font-semibold break-words">{meeting.title}</h2>
          <p className="mt-1 mb-6 text-label text-muted">{dateTime(meeting.createdAtMs)}</p>
          <MeetingOverview meeting={meeting} />
        </>
      ) : (
        <p className="text-muted">Details of a meeting appear here.</p>
      )}
    </aside>
  );
}
