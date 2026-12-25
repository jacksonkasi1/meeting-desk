import { useEffect } from "react";
import { create } from "zustand";

/** What the Record button of the top bar does on the open page, instead of starting a new recording. */
export interface RecordOffer {
  /** Such as "Resume Recording". */
  label: string;
  run: () => void;
}

/**
 * The place for a page to change the main part of the Record button: a
 * finished meeting can offer to go on with it here. A page sets it while it is
 * open and clears it when it closes. Null starts a new recording.
 */
export const useRecordOffer = create<{ offer: RecordOffer | null; own: number }>(() => ({ offer: null, own: 0 }));

export const offerRecording = (offer: RecordOffer | null) => useRecordOffer.setState({ offer });

/** For a screen whose own large button starts a recording: the one in the top bar is away meanwhile. */
export function useOwnRecordButton(): void {
  useEffect(() => {
    useRecordOffer.setState((s) => ({ own: s.own + 1 }));
    return () => useRecordOffer.setState((s) => ({ own: s.own - 1 }));
  }, []);
}
