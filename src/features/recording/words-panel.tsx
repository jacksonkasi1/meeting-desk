import type { RefObject } from "react";
import { LiveFeed } from "@/features/live/live-feed";
import type { LiveTarget } from "@/features/live/use-live-target";
import { SoundView } from "./sound-view";
import type { LiveWords } from "./use-live-words";

interface WordsPanelProps {
  live: LiveWords;
  scrollerRef?: RefObject<HTMLDivElement | null>;
  target?: LiveTarget | null;
}

/** The words as they are spoken, or the sound when there are none. */
export function WordsPanel({ live, scrollerRef, target }: WordsPanelProps) {
  if (!live.words) return <SoundView message={live.message} />;
  return <LiveFeed lines={live.lines} waiting={live.waiting} scrollerRef={scrollerRef} target={target} />;
}
