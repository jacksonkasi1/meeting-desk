import { MoveToFolder } from "@/features/folders/move-to-folder";
import type { Meeting } from "@/types";

interface MeetingFactsProps {
  meeting: Pick<Meeting, "id" | "title" | "folderId">;
  /** The date first, then the rest. */
  facts: string[];
}

/** One line under the title: the date and the folder as tags, and what else there is to say. */
export function MeetingFacts({ meeting, facts: [date, ...rest] }: MeetingFactsProps) {
  return (
    <div className="flex min-w-0 items-center gap-2 text-caption">
      <span className="flex h-6.5 shrink-0 items-center rounded-control border border-line px-2">{date}</span>
      <MoveToFolder meeting={meeting} openFolder={null} alwaysShow />
      {rest.length > 0 && <p className="min-w-0 truncate pl-0.5 text-muted">{rest.join(" · ")}</p>}
    </div>
  );
}
