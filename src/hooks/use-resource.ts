import { useCallback, useEffect, useState } from "react";
import { latestOnly } from "@/lib/latest";
import { type ChangeEvent, on, toAppError } from "@/services/api";
import type { AppError } from "@/types";

export interface Resource<T> {
  data: T | null;
  error: AppError | null;
  reload: () => void;
  /** Replaces the data with a newer value returned by a command. */
  set: (data: T) => void;
}

/**
 * Loads data and refetches when `load` changes or the event fires. Pass a
 * memoised `load`. Older responses never overwrite newer data.
 */
export function useResource<T>(load: () => Promise<T>, event: ChangeEvent): Resource<T> {
  const [state, setState] = useState<{ data: T | null; error: AppError | null }>({
    data: null,
    error: null,
  });
  const [request] = useState(latestOnly);

  const reload = useCallback(() => {
    const newest = request();
    load().then(
      (data) => {
        if (newest()) setState({ data, error: null });
      },
      (cause: unknown) => {
        if (newest()) setState((s) => ({ ...s, error: toAppError(cause) }));
      },
    );
  }, [load, request]);

  const set = useCallback((data: T) => {
    request();
    setState({ data, error: null });
  }, [request]);

  useEffect(() => {
    reload();
    return on(event, reload);
  }, [reload, event]);

  return { ...state, reload, set };
}
