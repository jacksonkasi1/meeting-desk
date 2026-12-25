import { WandSparkles } from "lucide-react";
import { useCallback, useRef } from "react";
import { DictationBar } from "@/features/dictation/dictation-bar";
import { cn } from "@/lib/cn";
import { dictation, float } from "@/services/float";
import type { DictationStatus, FloatPlace, VoiceService } from "@/types";
import { ORIGIN } from "./places";
import { tell } from "./tell";

interface LiveBarProps {
  place: FloatPlace;
  status: DictationStatus;
  /** Who hears this, if not only this Mac. */
  voice: VoiceService | null;
  /** The words say how to change the selected text. */
  rewrites: boolean;
  pointed: string | null;
  onHeight: (height: number) => void;
}

const ALONG: Record<FloatPlace, string> = { bottom: "items-center", left: "items-start", right: "items-end" };

/** Listening, and reading the last words. Then the text itself is the sign that it worked. */
export function LiveBar({ place, status, voice, rewrites, pointed, onHeight }: LiveBarProps) {
  const label = useRef<HTMLDivElement>(null);
  const withLabel = useCallback((height: number) => onHeight(height + (label.current?.offsetHeight ?? 0)), [onHeight]);
  return (
    <div className={cn("flex max-w-full flex-col", ALONG[place])}>
      {rewrites && (
        <div ref={label} className="max-w-full pb-1 animate-float-in">
          <p className="flex items-center gap-1.5 rounded-full border border-float-line bg-float px-2.5 py-1 text-caption text-float-ink">
            <WandSparkles aria-hidden className="size-3 shrink-0 text-float-accent" />
            <span className="truncate">Say how to change the selected text</span>
          </p>
        </div>
      )}
      <DictationBar
        status={status}
        voice={voice}
        showFinish={false}
        pointed={pointed}
        onHeight={withLabel}
        onCancel={() => tell(dictation.cancel())}
        onFinish={() => tell(float.press("dictate"))}
        className={ORIGIN[place]}
      />
    </div>
  );
}
