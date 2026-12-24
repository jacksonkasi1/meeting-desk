// Adapted from Handy's recording overlay (src/overlay/RecordingOverlay.tsx),
// MIT License, Copyright (c) 2025 CJ Pais. See THIRD_PARTY_NOTICES.md.
import { Check, X } from "lucide-react";
import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { cn } from "@/lib/cn";
import { clock } from "@/lib/format";
import type { DictationStatus } from "@/types";
import { BarButton } from "./bar-button";
import "./dictation-bar.css";
import { LevelWave } from "./level-wave";
import { PHASE_NAME } from "./phase";
import { SpokenWords } from "./spoken-words";
import { useElapsed } from "./use-elapsed";
import { useSlow } from "./use-slow";
import { useWords } from "./use-words";

export const CANCEL = "Cancel dictation";
export const FINISH = "Finish dictation";

interface DictationBarProps {
  status: DictationStatus;
  onCancel: () => void;
  onFinish: () => void;
  /** Always there beside the timer; otherwise only while the bar is pointed at. */
  showFinish: boolean;
  /** What is pointed at, where WebKit does not notice it. Null for nothing. */
  pointed?: string | null;
  /** Beside the tick once the text is in place. */
  after?: ReactNode;
  /** The height it grows or shrinks to, before it does. */
  onHeight?: (height: number) => void;
  className?: string;
}

/** A pill with the level that opens into a panel once there are words. */
export function DictationBar(props: DictationBarProps) {
  const { status, onCancel, onFinish, showFinish, pointed, after, onHeight, className } = props;
  const { phase } = status;
  const words = useWords("id" in status ? status.id : 0);
  const elapsed = useElapsed(phase === "listening");
  const slow = useSlow(phase === "listening" && status.waitingForModel);
  const hasWords = Boolean(words.settled || words.partial);
  // It does not close again between the notice and the first words.
  const [noticed, setNoticed] = useState(false);
  if (slow && !noticed) setNoticed(true);

  const listening = phase === "starting" || phase === "listening";
  const open = (hasWords && (listening || phase === "finishing")) || (noticed && listening);
  const size = open ? "open" : listening && !showFinish ? "pill" : "working";

  const bar = useRef<HTMLDivElement>(null);
  const text = useRef<HTMLDivElement>(null);
  const row = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const border = (bar.current?.offsetHeight ?? 0) - (bar.current?.clientHeight ?? 0);
    onHeight?.(border + (row.current?.offsetHeight ?? 0) + (open ? (text.current?.offsetHeight ?? 0) : 0));
  }, [onHeight, open, words]);

  const cancel = (
    <BarButton label={CANCEL} pointed={pointed === CANCEL} onPress={onCancel}>
      <X strokeWidth={2.5} />
    </BarButton>
  );
  return (
    <div
      ref={bar}
      role="group"
      aria-label="Dictation"
      data-point={pointed === undefined ? undefined : "bar"}
      data-size={size}
      className={cn("dictation-bar", className)}
    >
      <SpokenWords
        ref={text}
        {...words}
        listening={listening}
        notice={slow && !hasWords ? "Getting ready…" : undefined}
      />
      <span role="status" className="sr-only">{PHASE_NAME[phase]}</span>
      <div ref={row} className="dictation-row">
        {listening ? (
          <>
            <span aria-hidden data-ready={phase === "listening" || undefined} className="dictation-dot" />
            <LevelWave ready={phase === "listening"} />
            <div className="flex items-center gap-1.5 justify-self-end">
              {/* In the small pill there is room for one of the two. */}
              {(showFinish || open || !pointed) && (
                <span role="timer" aria-label="Elapsed time" className="text-caption text-float-muted tabular-nums">
                  {clock(elapsed)}
                </span>
              )}
              <BarButton
                label={FINISH}
                pointed={pointed === FINISH}
                onPress={onFinish}
                unseen={!showFinish && !pointed}
                className="text-float-accent"
              >
                <Check strokeWidth={3} />
              </BarButton>
              {cancel}
            </div>
          </>
        ) : phase === "finishing" ? (
          <>
            <span aria-hidden className="dictation-spinner" />
            <span aria-hidden className="px-2 text-caption text-float-muted">Finishing…</span>
            <div className="justify-self-end">{cancel}</div>
          </>
        ) : (
          <>
            <Check aria-hidden className="ml-1 size-4 text-float-accent" strokeWidth={2.5} />
            <span aria-hidden className="px-2 text-caption text-float-muted">{after ? "" : "Done"}</span>
            <div className="flex items-center gap-1 justify-self-end">{after}</div>
          </>
        )}
      </div>
    </div>
  );
}
