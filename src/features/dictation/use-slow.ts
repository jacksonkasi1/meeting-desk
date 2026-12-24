import { useEffect, useState } from "react";

/** Waiting that is over sooner is not worth a word. */
const SLOW_MS = 2000;

/** Whether something has been awaited for long. */
export function useSlow(waiting: boolean): boolean {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    if (!waiting) return;
    const timer = setTimeout(() => setSlow(true), SLOW_MS);
    return () => {
      clearTimeout(timer);
      setSlow(false);
    };
  }, [waiting]);
  return slow;
}
