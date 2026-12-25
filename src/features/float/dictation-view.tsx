import type { RefObject } from "react";
import type { FloatStatus } from "@/types";
import { FailedCard } from "./failed-card";
import { LiveBar } from "./live-bar";
import { ResultCard } from "./result-card";
import { useHeight } from "./use-height";

interface DictationViewProps {
  status: FloatStatus;
  pointed: string | null;
  stage: RefObject<HTMLElement | null>;
}

/** One dictation from its first sound to its end. */
export function DictationView({ status: { place, dictation, voice, rewrites }, pointed, stage }: DictationViewProps) {
  const shared = { place, pointed, onHeight: useHeight(stage) };
  switch (dictation.phase) {
    case "card":
      return <ResultCard {...shared} status={dictation} />;
    case "failed":
      return <FailedCard {...shared} status={dictation} />;
    default:
      return <LiveBar {...shared} status={dictation} voice={voice} rewrites={rewrites} />;
  }
}
