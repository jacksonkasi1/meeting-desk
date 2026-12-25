import type { MeetingListItem } from "@/types";

/** A day is named by its noon, so that it stays the same day when the clocks change. */
export function shiftDay(at: number, days: number): number {
  const date = new Date(at);
  date.setHours(12, 0, 0, 0);
  date.setDate(date.getDate() + days);
  return date.getTime();
}

export const dayOf = (at: number): number => shiftDay(at, 0);

/** The same day of another month, or its last one where that month is shorter. */
export function shiftMonth(at: number, months: number): number {
  const date = new Date(dayOf(at));
  const day = date.getDate();
  date.setDate(1);
  date.setMonth(date.getMonth() + months);
  const last = new Date(date.getFullYear(), date.getMonth() + 1, 0).getDate();
  date.setDate(Math.min(day, last));
  return date.getTime();
}

/** The seven days of the week `at` lies in, from Sunday. */
export const weekOf = (at: number): number[] =>
  Array.from({ length: 7 }, (_, index) => shiftDay(at, index - new Date(at).getDay()));

/** Where a key leads from a day: arrows by a day or a week, Home and End within the week, Page Up and Down by a month. */
export function dayForKey(key: string, at: number): number | null {
  const week = weekOf(at);
  switch (key) {
    case "ArrowLeft":
      return shiftDay(at, -1);
    case "ArrowRight":
      return shiftDay(at, 1);
    case "ArrowUp":
      return shiftDay(at, -7);
    case "ArrowDown":
      return shiftDay(at, 7);
    case "Home":
      return week[0] ?? at;
    case "End":
      return week[6] ?? at;
    case "PageUp":
      return shiftMonth(at, -1);
    case "PageDown":
      return shiftMonth(at, 1);
    default:
      return null;
  }
}

/** The meetings of each day, the earliest first. */
export function meetingsByDay(items: MeetingListItem[]): Map<number, MeetingListItem[]> {
  const days = new Map<number, MeetingListItem[]>();
  const inOrder = [...items].sort((a, b) => a.meeting.createdAtMs - b.meeting.createdAtMs);
  for (const item of inOrder) {
    const day = dayOf(item.meeting.createdAtMs);
    const members = days.get(day);
    if (members) members.push(item);
    else days.set(day, [item]);
  }
  return days;
}
