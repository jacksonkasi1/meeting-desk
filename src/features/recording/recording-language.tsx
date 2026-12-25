import { useEffect } from "react";
import { LanguagePicker } from "@/components/language-picker";
import { notifyError } from "@/stores/toasts";
import { useRecordingChanges } from "./use-recording-changes";

/** The language that is being written down, at the end of the line with the tabs. It can change while recording. */
export function RecordingLanguage({ language }: { language: string | null }) {
  const { error, setLanguage } = useRecordingChanges();
  useEffect(() => {
    if (error) notifyError(error);
  }, [error]);
  return (
    <LanguagePicker
      value={language}
      onChange={(next) => void setLanguage(next)}
      className="h-7 border-transparent bg-transparent text-muted hover:bg-hover hover:text-ink"
    />
  );
}
