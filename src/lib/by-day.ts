import { dayHeading } from "@/lib/format";

/** Things under the day they are from, in the order they come in. */
export function groupByDay<T>(items: T[], at: (item: T) => number): Map<string, T[]> {
  const days = new Map<string, T[]>();
  for (const item of items) {
    const day = dayHeading(at(item));
    const members = days.get(day);
    if (members) members.push(item);
    else days.set(day, [item]);
  }
  return days;
}
