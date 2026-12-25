import { Slider } from "radix-ui";
import { type KeyboardEvent, useState } from "react";
import { clock } from "@/lib/format";

/** How far an arrow key moves. */
const STEP_MS = 5000;

interface PlayerSliderProps {
  positionMs: number;
  durationMs: number;
  onSeek: (ms: number) => void;
}

/** Where the sound is in the meeting. Dragging moves it once the dot is let go. */
export function PlayerSlider({ positionMs, durationMs, onSeek }: PlayerSliderProps) {
  const [dragged, setDragged] = useState<number | null>(null);
  const shown = Math.min(dragged ?? positionMs, durationMs);

  const onKeyDown = (event: KeyboardEvent) => {
    const by = { ArrowLeft: -STEP_MS, ArrowDown: -STEP_MS, ArrowRight: STEP_MS, ArrowUp: STEP_MS }[event.key];
    if (!by) return;
    // Otherwise the slider would move by its own small step.
    event.preventDefault();
    onSeek(shown + by);
  };

  return (
    <Slider.Root
      min={0}
      max={Math.max(durationMs, 1)}
      step={100}
      value={[shown]}
      onValueChange={([value]) => setDragged(value ?? null)}
      onValueCommit={([value]) => {
        setDragged(null);
        if (value !== undefined) onSeek(value);
      }}
      onKeyDown={onKeyDown}
      className="relative flex h-7 min-w-0 flex-1 cursor-pointer touch-none items-center select-none"
    >
      <Slider.Track className="relative h-1 grow rounded-full bg-press">
        <Slider.Range className="absolute h-full rounded-full bg-accent" />
      </Slider.Track>
      <Slider.Thumb
        aria-label="Position"
        aria-valuetext={`${clock(shown)} of ${clock(durationMs)}`}
        className="block size-3 rounded-full bg-accent outline-offset-2 outline-focus focus-visible:outline-2"
      />
    </Slider.Root>
  );
}
