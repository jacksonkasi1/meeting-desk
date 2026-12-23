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
  selectedId: string | null;
  /** The pointer or the keyboard has reached this meeting. */
  onPoint: (id: string) => void;
}

export function MeetingGroups({ items, query, selectedId, onPoint }: MeetingGroupsProps) {
  const point = ({ target }: SyntheticEvent) => {
    // Events from a row's open menu bubble here too, from outside any row.
    const id = (target as HTMLElement).closest<HTMLElement>("[data-meeting]")?.dataset.meeting;
    if (id) onPoint(id);
  };
  return (
    <div onKeyDown={onArrowKeys} onPointerOver={point} onFocus={point} className="-mx-2.5">
      {[...byDay(items)].map(([day, members]) => (
        <section key={day} aria-label={day} className="mb-5">
          <h2 className="mb-1.5 px-2.5 text-micro font-medium tracking-wider text-muted uppercase">
            {day}
          </h2>
          <ul className="space-y-0.5">
            {members.map((item) => (
              <MeetingRow
                key={item.meeting.id}
                item={item}
                query={query}
                selected={item.meeting.id === selectedId}
              />
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
