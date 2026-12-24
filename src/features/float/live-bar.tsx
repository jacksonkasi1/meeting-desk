import { Copy, Undo2 } from "lucide-react";
import { DictationBar } from "@/features/dictation/dictation-bar";
import { dictation, float } from "@/services/float";
import type { DictationStatus, FloatPlace } from "@/types";
import { FloatButton, WORDS } from "./float-button";
import { ORIGIN } from "./places";
import { tell } from "./tell";

interface LiveBarProps {
  place: FloatPlace;
  status: DictationStatus;
  pointed: string | null;
  onHeight: (height: number) => void;
}

/** Listening, reading the last words, and the tick with what can still be done. */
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
      after={
        <>
          {status.phase === "done" && status.canUndo && (
            <FloatButton point="undo" pointed={pointed} onPress={() => tell(dictation.undo())} className={WORDS}>
              <Undo2 aria-hidden className="mr-1 size-3" /> Undo
            </FloatButton>
          )}
          <FloatButton point="copy" pointed={pointed} onPress={() => tell(dictation.copy())} className={WORDS}>
            <Copy aria-hidden className="mr-1 size-3" /> Copy
          </FloatButton>
        </>
      }
    />
  );
}
