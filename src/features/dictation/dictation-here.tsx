import { useEffect } from "react";
import { useSettings } from "@/stores/settings";
import { DictationBar } from "./dictation-bar";
import { cancelDictation, dictateInto, escapeDictation, useDictationHere } from "./here";

/** The bar beside the text that is dictated into, and nothing otherwise. */
export function DictationHere({ field }: { field: string }) {
  const status = useDictationHere((s) => (s.field === field && s.status.phase !== "idle" ? s.status : null));
  const voice = useSettings((s) => s.settings?.online.voice);
  const shown = status !== null;
  useEffect(() => {
    if (!shown) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      void escapeDictation();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [shown]);
  if (!status) return null;
  return (
    <DictationBar
      status={status}
      showFinish
      voice={voice}
      className="shadow-pop"
      onCancel={() => void cancelDictation()}
      onFinish={() => void dictateInto(field)}
    />
  );
}
