import { useEffect } from "react";

const POLL_MS = 3000;

/** For what macOS sends no event about. `refresh` must be stable. */
export function usePolling(refresh: () => Promise<void>, active = true): void {
  useEffect(() => {
    if (!active) return;
    const first = setTimeout(() => void refresh(), 0);
    const timer = setInterval(() => void refresh(), POLL_MS);
    return () => {
      clearTimeout(first);
      clearInterval(timer);
    };
  }, [refresh, active]);
}
