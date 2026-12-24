import { DictationBar } from "@/features/dictation/dictation-bar";
import { dictation, float } from "@/services/float";
import type { DictationStatus, FloatPlace } from "@/types";
import { ORIGIN } from "./places";
import { tell } from "./tell";

interface LiveBarProps {
  place: FloatPlace;
  status: DictationStatus;
  pointed: string | null;
  onHeight: (height: number) => void;
}

/** Listening, and reading the last words. Then the text itself is the sign that it worked. */
export function LiveBar({ place, status, pointed, onHeight }: LiveBarProps) {
  return (
    <DictationBar
      status={status}
      showFinish={false}
      pointed={pointed}
      onHeight={onHeight}
      onCancel={() => tell(dictation.cancel())}
      onFinish={() => tell(float.press("dictate"))}
      className={ORIGIN[place]}
    />
  );
}
