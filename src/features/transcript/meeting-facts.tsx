import { MoveToFolder } from "@/features/folders/move-to-folder";
import type { Meeting } from "@/types";

interface MeetingFactsProps {
  meeting: Pick<Meeting, "id" | "title" | "folderId">;
  facts: string[];
}

/** One line under the title: the date and the like, cut where there is no room, and the folder. */
export function MeetingFacts({ meeting, facts }: MeetingFactsProps) {
  return (
    <div className="flex min-w-0 items-center gap-2">
      <p className="min-w-0 truncate text-label text-muted">{facts.join(" · ")}</p>
      <span aria-hidden className="hidden text-muted/50 @xl:inline">·</span>
      <MoveToFolder meeting={meeting} openFolder={null} alwaysShow />
    </div>
  );
}
