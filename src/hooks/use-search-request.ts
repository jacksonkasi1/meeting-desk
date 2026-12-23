import { useEffect, useEffectEvent } from "react";
import { useNav } from "@/stores/nav";

/** A search that opened later than this would take the keyboard by surprise. */
const EXPIRES_MS = 2000;

/** Runs `onRequest` when Cmd+F asks this screen for its search field. */
export function useSearchRequest(onRequest: () => void): void {
  const requestedAt = useNav((s) => s.searchRequestedAt);
  const handle = useEffectEvent(onRequest);
  useEffect(() => {
    if (requestedAt === null) return;
    useNav.setState({ searchRequestedAt: null });
    if (Date.now() - requestedAt < EXPIRES_MS) handle();
  }, [requestedAt]);
}
