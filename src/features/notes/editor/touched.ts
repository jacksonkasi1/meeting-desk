import type { Transaction } from "@tiptap/pm/state";
import { Mapping } from "@tiptap/pm/transform";

export interface Range {
  from: number;
  to: number;
}

/** Where content was put or taken away, as places in the document after it all. */
export function touchedRanges(transactions: readonly Transaction[]): Range[] {
  const maps = transactions.flatMap((tr) => tr.mapping.maps);
  return maps.flatMap((map, index) => {
    const later = new Mapping(maps.slice(index + 1));
    const ranges: Range[] = [];
    map.forEach((_from, _to, from, to) => ranges.push({ from: later.map(from, -1), to: later.map(to, 1) }));
    return ranges;
  });
}
