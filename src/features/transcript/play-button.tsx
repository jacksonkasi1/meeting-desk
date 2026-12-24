import { Play, Square } from "lucide-react";
import type { Segment } from "@/types";
import { RowButton } from "./row-button";
import type { SegmentHandlers } from "./segment-menu";

interface PlayButtonProps {
  segment: Segment;
  play: SegmentHandlers["play"];
  playing: boolean;
  tabIndex: number;
}

/** Nothing at all once the audio is gone. */
export function PlayButton({ segment, play, playing, tabIndex }: PlayButtonProps) {
  if (!play) return null;
  return (
    <RowButton
      icon={playing ? <Square aria-hidden /> : <Play aria-hidden />}
      label={playing ? "Stop" : "Play"}
      shortcut="P"
      tabIndex={tabIndex}
      onClick={() => play(segment)}
      className="[&_svg]:size-3.5"
    />
  );
}
