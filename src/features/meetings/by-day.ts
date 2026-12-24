import { dayHeading } from "@/lib/format";
import type { MeetingListItem } from "@/types";

export const newestFirst = (items: MeetingListItem[]) =>
  [...items].sort((a, b) => b.meeting.createdAtMs - a.meeting.createdAtMs);

/** Meetings, newest first, under the day they took place. */
export function byDay(items: MeetingListItem[]): Map<string, MeetingListItem[]> {
  const days = new Map<string, MeetingListItem[]>();
  for (const item of items) {
    const day = dayHeading(item.meeting.createdAtMs);
    const members = days.get(day);
    if (members) members.push(item);
    else days.set(day, [item]);
  }
  return days;
}
