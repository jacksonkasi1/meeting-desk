import { useEffect } from "react";

const POLL_MS = 3000;

/**
 * For what macOS sends no event about. `refresh` must be stable. A window that
 * cannot be seen asks nothing, and asks at once when it is shown again.
 */
export function usePolling(refresh: () => Promise<void>, active = true): void {
  useEffect(() => {
    if (!active) return;
    const ask = () => {
      if (!document.hidden) void refresh();
    };
    const first = setTimeout(() => void refresh(), 0);
    const timer = setInterval(ask, POLL_MS);
    document.addEventListener("visibilitychange", ask);
    return () => {
      clearTimeout(first);
      clearInterval(timer);
      document.removeEventListener("visibilitychange", ask);
    };
  }, [refresh, active]);
}
