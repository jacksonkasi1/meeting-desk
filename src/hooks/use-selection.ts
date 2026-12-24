import { type MouseEvent, useState } from "react";

export interface Selection {
  ids: string[];
  has: (id: string) => boolean;
  toggle: (id: string) => void;
  /** Everything from the last one chosen to this one; `start` is used if there is none. */
  extend: (id: string, start?: string) => void;
  all: () => void;
  clear: () => void;
  /**
   * A click on a row: ⌘ adds or removes it, Shift takes all up to it, and while
   * some are chosen so does a plain click. False if the row should open.
   */
  click: (id: string, event: MouseEvent) => boolean;
}

interface State {
  picked: ReadonlySet<string>;
  anchor: string | null;
}

const NOTHING: State = { picked: new Set(), anchor: null };

/** Several rows of a list, as in Finder. `order` is what the list shows, from the top. */
export function useSelection(order: string[]): Selection {
  const [{ picked, anchor }, set] = useState(NOTHING);
  // What a filter hides or somebody deleted is not selected any more.
  const ids = order.filter((id) => picked.has(id));

  const toggle = (id: string) => {
    const next = new Set(ids);
    if (!next.delete(id)) next.add(id);
    set({ picked: next, anchor: id });
  };
  const extend = (id: string, start = id) => {
    const first = anchor !== null && ids.length > 0 && order.includes(anchor) ? anchor : start;
    const from = order.indexOf(first);
    const to = order.indexOf(id);
    set({ picked: new Set(order.slice(Math.min(from, to), Math.max(from, to) + 1)), anchor: first });
  };
  return {
    ids,
    has: (id) => picked.has(id),
    toggle,
    extend,
    all: () => set({ picked: new Set(order), anchor: order[0] ?? null }),
    clear: () => set(NOTHING),
    click: (id, event) => {
      if (event.shiftKey) extend(id);
      // Return on a row counts as a click without a pointer, and opens.
      else if (event.metaKey || (ids.length > 0 && event.detail > 0)) toggle(id);
      else return false;
      return true;
    },
  };
}
