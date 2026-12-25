import { useEffect, useState } from "react";
import { useDebounced } from "@/hooks/use-debounced";
import { latestOnly } from "@/lib/latest";
import { api, toAppError } from "@/services/api";
import type { AppError, MeetingListItem } from "@/types";

const DEBOUNCE_MS = 120;
/** More than fits is no help; the list of meetings shows them all. */
const MOST = 12;

const newest = latestOnly();

export interface SearchAll {
  /** Null until the first answer. Empty when it failed. */
  found: MeetingListItem[] | null;
  /** Why the meetings could not be searched. Not the same as finding none. */
  error: AppError | null;
  retry: () => void;
}

/** The meetings with these words in their name, transcript or notes; the latest ones without words. */
export function useSearchAll(text: string): SearchAll {
  const wanted = useDebounced(text.trim(), DEBOUNCE_MS);
  const [state, setState] = useState<Pick<SearchAll, "found" | "error">>({ found: null, error: null });
  const [tries, setTries] = useState(0);
  useEffect(() => {
    const current = newest();
    const query = { text: wanted || null, statuses: [], fromMs: null, toMs: null, folderId: null };
    api.listMeetings(query).then(
      (items) => current() && setState({ found: items.slice(0, MOST), error: null }),
      (cause: unknown) => current() && setState({ found: [], error: toAppError(cause) }),
    );
  }, [wanted, tries]);
  return { ...state, retry: () => setTries((n) => n + 1) };
}
