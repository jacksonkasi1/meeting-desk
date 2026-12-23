import type { SyntheticEvent } from "react";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { dayHeading } from "@/lib/format";
import type { MeetingListItem } from "@/types";
import { MeetingRow } from "./meeting-row";

function byDay(items: MeetingListItem[]): Map<string, MeetingListItem[]> {
  const days = new Map<string, MeetingListItem[]>();
  const newestFirst = [...items].sort((a, b) => b.meeting.createdAtMs - a.meeting.createdAtMs);
  for (const item of newestFirst) {
    const day = dayHeading(item.meeting.createdAtMs);
    const members = days.get(day);
    if (members) members.push(item);
    else days.set(day, [item]);
  }
  return days;
}

interface MeetingGroupsProps {
  items: MeetingListItem[];
  query: string;
  /** The pointer or the keyboard has reached this meeting. */
  onPoint: (id: string) => void;
}

export function MeetingGroups({ items, query, onPoint }: MeetingGroupsProps) {
  const point = ({ target }: SyntheticEvent) => {
    // Events from a row's open menu bubble here too, from outside any row.
    const id = (target as HTMLElement).closest<HTMLElement>("[data-meeting]")?.dataset.meeting;
    if (id) onPoint(id);
  };
  return (
    <div onKeyDown={onArrowKeys} onPointerOver={point} onFocus={point} className="-mx-3">
      {[...byDay(items)].map(([day, members]) => (
        <section key={day} aria-label={day} className="mb-6">
          <h2 className="mb-1.5 px-3 text-caption font-medium text-muted">{day}</h2>
          <ul>
            {members.map((item) => (
              <MeetingRow key={item.meeting.id} item={item} query={query} />
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
