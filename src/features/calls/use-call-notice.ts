import { useEffect, useState } from "react";
import { api, on } from "@/services/api";
import type { CallNotice } from "@/types";

/** The open question about a call in another app, if there is one. An offer goes after a few seconds. */
export function useCallNotice(): CallNotice | null {
  const [notice, setNotice] = useState<CallNotice | null>(null);
  useEffect(() => {
    let told = false;
    const stop = on("call-notice", (next) => {
      told = true;
      setNotice(next);
    });
    // It may have come before this window could listen. An event is newer.
    api.callNotice().then((first) => !told && setNotice(first), () => undefined);
    return () => {
      told = true;
      stop();
    };
  }, []);
  return notice?.quiet ? null : notice;
}
