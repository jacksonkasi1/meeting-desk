import { useCallback, useLayoutEffect, useRef } from "react";

/** A function that never changes for memoised rows, and always does the newest thing. */
export function useLatest<A extends unknown[], R>(run: (...args: A) => R): (...args: A) => R {
  const latest = useRef(run);
  useLayoutEffect(() => {
    latest.current = run;
  });
  return useCallback((...args: A) => latest.current(...args), []);
}
