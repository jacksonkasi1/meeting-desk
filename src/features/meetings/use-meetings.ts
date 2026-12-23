import { useCallback } from "react";
import { useDebounced } from "@/hooks/use-debounced";
import { type Resource, useResource } from "@/hooks/use-resource";
import { api } from "@/services/api";
import type { MeetingListItem } from "@/types";
import { isFiltered, toQuery, useFilters } from "./filters";

const DEBOUNCE_MS = 200;

export interface MeetingList {
  items: MeetingListItem[];
  folderId: string | null;
  /** These are all meetings there are, not only the ones that match. */
  everything: boolean;
}

export function useMeetings(): Resource<MeetingList> {
  const { text, date, status, folderId } = useFilters();
  const search = useDebounced(text.trim(), DEBOUNCE_MS);

  const load = useCallback(async () => {
    const filters = { text: search, date, status, folderId };
    return {
      items: await api.listMeetings(toQuery(filters)),
      folderId,
      everything: folderId === null && !isFiltered(filters),
    };
  }, [search, date, status, folderId]);
  const { data, ...rest } = useResource(load, "meetings-changed");
  // Never shows one folder's meetings under the name of another.
  return { ...rest, data: data?.folderId === folderId ? data : null };
}
