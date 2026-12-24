import { useEffect, useState } from "react";

const TICK_MS = 250;

/** Milliseconds since the microphone was first heard. */
export function useElapsed(running: boolean): number {
  const [elapsed, setElapsed] = useState(0);
  useEffect(() => {
    if (!running) return;
    const from = Date.now();
    const timer = setInterval(() => setElapsed(Date.now() - from), TICK_MS);
    return () => clearInterval(timer);
  }, [running]);
  return elapsed;
}
