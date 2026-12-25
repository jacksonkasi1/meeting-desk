import { useEffect } from "react";
import type { Meeting } from "@/types";
import { openPlayer, pause } from "./player";
import { usePlayerKeys } from "./use-player-keys";

/**
 * The player of a meeting whose audio is there, for as long as it is on the
 * screen. `showing` says whether its bar can be seen: sound without a way to
 * stop it in sight would be wrong, so it pauses when the bar goes.
 */
export function useMeetingPlayer(meeting: Meeting, audible: boolean, showing: boolean): void {
  const { id } = meeting;
  // Only when another meeting opens or its audio goes, not when its title changes.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => (audible ? openPlayer(meeting) : undefined), [id, audible]);
  useEffect(() => {
    if (!showing) pause();
  }, [showing]);
  usePlayerKeys(audible && showing);
}
