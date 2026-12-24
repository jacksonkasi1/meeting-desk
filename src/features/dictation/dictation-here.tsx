import { useEffect } from "react";
import { DictationBar } from "./dictation-bar";
import { cancelDictation, dictateInto, useDictationHere } from "./here";

/** The bar beside the text that is dictated into, and nothing otherwise. */
export function DictationHere({ field }: { field: string }) {
  const status = useDictationHere((s) => (s.field === field && s.status.phase !== "idle" ? s.status : null));
  const shown = status !== null;
  useEffect(() => {
    if (!shown) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      void cancelDictation();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [shown]);
  if (!status) return null;
  return (
    <DictationBar
      status={status}
      showFinish
      className="shadow-pop"
      onCancel={() => void cancelDictation()}
      onFinish={() => void dictateInto(field)}
    />
  );
}
