import { useCallback, useEffect, useRef, useState } from "react";
import { latestOnly } from "@/lib/latest";
import { type ChangeEvent, on, toAppError } from "@/services/api";
import type { AppError } from "@/types";

export interface Resource<T> {
  data: T | null;
  error: AppError | null;
  reload: () => void;
  /** The same, but once for several calls in a row. */
  reloadSoon: () => void;
  /** Replaces the data with a newer value returned by a command. */
  set: (data: T) => void;
}

/**
 * Loads data and refetches when `load` changes or the event fires. Pass a
 * memoised `load`. Older responses never overwrite newer data. With `calmMs`
 * an event that fires often causes at most one request in that time.
 */
export function useResource<T>(load: () => Promise<T>, event: ChangeEvent, calmMs = 0): Resource<T> {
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

  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const reloadSoon = useCallback(() => {
    timer.current ??= setTimeout(() => {
      timer.current = undefined;
      reload();
    }, calmMs);
  }, [reload, calmMs]);

  useEffect(() => {
    reload();
    const off = on(event, calmMs > 0 ? reloadSoon : reload);
    return () => {
      off();
      clearTimeout(timer.current);
      timer.current = undefined;
    };
  }, [reload, reloadSoon, event, calmMs]);

  return { ...state, reload, reloadSoon, set };
}
