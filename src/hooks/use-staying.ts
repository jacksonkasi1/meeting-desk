import { useEffect, useState } from "react";

/** As `--animate-panel-out` and `--animate-dock-out`. */
const LEAVING_MS = 200;

/** Whether something is still on the screen: while it is open, and then for as long as it takes to slide away. */
export function useStaying(open: boolean): boolean {
  const [stays, setStays] = useState(open);
  if (open && !stays) setStays(true);
  useEffect(() => {
    if (open) return;
    const timer = setTimeout(() => setStays(false), LEAVING_MS);
    return () => clearTimeout(timer);
  }, [open]);
  return open || stays;
}
