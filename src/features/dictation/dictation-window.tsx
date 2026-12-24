import { useEffect } from "react";
import { DictationHere } from "./dictation-here";
import { followDictation, PLAIN } from "./here";
import { useReportField } from "./use-report-field";

/**
 * Lets the shortcut write into every text field of this window. Once in each
 * window. A field without a microphone of its own has its bar down here.
 */
export function DictationWindow() {
  useEffect(followDictation, []);
  useReportField();
  return (
    <div className="pointer-events-none fixed inset-x-0 bottom-5 z-60 flex justify-center px-3 *:pointer-events-auto">
      <DictationHere field={PLAIN} />
    </div>
  );
}
