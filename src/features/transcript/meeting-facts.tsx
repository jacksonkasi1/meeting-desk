import { Calendar, UsersRound } from "lucide-react";
import type { ReactNode } from "react";
import { MoveToFolder } from "@/features/folders/move-to-folder";
import { cn } from "@/lib/cn";
import type { Meeting } from "@/types";

interface MeetingFactsProps {
  meeting: Pick<Meeting, "id" | "title" | "folderId">;
  /** The date first, then the rest. */
  facts: string[];
  /** Who spoke, if that is known. */
  people?: string[];
}

/** More names than this would push the folder off the line. */
const NAMED = 2;

const listed = (people: string[]): string =>
  people.slice(0, NAMED).join(", ") + (people.length > NAMED ? ` + ${people.length - NAMED}` : "");

/** One line under the title: the date and the folder as tags, and what else there is to say. */
export function MeetingFacts({ meeting, facts: [date, ...rest], people = [] }: MeetingFactsProps) {
  return (
    <div className="flex min-w-0 items-center gap-2 text-caption">
      <Fact icon={<Calendar />} whole>{date}</Fact>
      {people.length > 0 && <Fact icon={<UsersRound />}>{listed(people)}</Fact>}
      <MoveToFolder meeting={meeting} openFolder={null} alwaysShow />
      {rest.length > 0 && <p className="min-w-0 truncate pl-0.5 text-muted">{rest.join(" · ")}</p>}
    </div>
  );
}

function Fact({ icon, whole = false, children }: { icon: ReactNode; whole?: boolean; children: ReactNode }) {
  return (
    <span
      className={cn(
        "flex h-7.5 max-w-64 min-w-0 items-center gap-1.5 rounded-control border border-line px-2.5 text-muted [&_svg]:size-3.5 [&_svg]:shrink-0 [&_svg]:stroke-[1.75]",
        whole && "shrink-0",
      )}
    >
      <span aria-hidden className="flex">{icon}</span>
      <span className="truncate">{children}</span>
    </span>
  );
}
