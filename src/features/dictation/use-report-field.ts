import { useEffect } from "react";
import { dictation } from "@/services/float";
import { isTextField } from "./insert-in-field";

const takesWords = (target: EventTarget | null): boolean =>
  target instanceof Element && (isTextField(target) || target.closest('[contenteditable="true"]') !== null);

/** Tells Rust whether a text of this window has the cursor. Once in each window. */
export function useReportField(): void {
  useEffect(() => {
    let told = false;
    const tell = (has: boolean) => {
      if (has === told) return;
      told = has;
      void dictation.field(has).catch(() => undefined);
    };
    const onFocusIn = ({ target }: FocusEvent) => tell(takesWords(target));
    // From one field to the next nothing changes.
    const onFocusOut = ({ relatedTarget }: FocusEvent) => tell(takesWords(relatedTarget));
    tell(takesWords(document.activeElement));
    document.addEventListener("focusin", onFocusIn);
    document.addEventListener("focusout", onFocusOut);
    return () => {
      document.removeEventListener("focusin", onFocusIn);
      document.removeEventListener("focusout", onFocusOut);
      tell(false);
    };
  }, []);
}
