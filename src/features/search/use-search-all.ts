import { useEffect, useState } from "react";
import { useDebounced } from "@/hooks/use-debounced";
import { latestOnly } from "@/lib/latest";
import { api } from "@/services/api";
import type { MeetingListItem } from "@/types";

const DEBOUNCE_MS = 120;
/** More than fits is no help; the list of meetings shows them all. */
const MOST = 12;

const newest = latestOnly();

/** The meetings with these words in their name, transcript or notes; the latest ones without words. */
export function useSearchAll(text: string): MeetingListItem[] | null {
  const wanted = useDebounced(text.trim(), DEBOUNCE_MS);
  const [found, setFound] = useState<MeetingListItem[] | null>(null);
  useEffect(() => {
    const current = newest();
    const query = { text: wanted || null, statuses: [], fromMs: null, toMs: null, folderId: null };
    api
      .listMeetings(query)
      .catch(() => [])
      .then((items) => current() && setFound(items.slice(0, MOST)));
  }, [wanted]);
  return found;
}
