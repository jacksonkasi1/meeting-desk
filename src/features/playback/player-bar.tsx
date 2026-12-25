import { Ellipsis, Pause, Play, Trash2 } from "lucide-react";
import { useState } from "react";
import { ActionMenu } from "@/components/ui/action-menu";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { Tooltip } from "@/components/ui/tooltip";
import { clock } from "@/lib/format";
import type { Meeting } from "@/types";
import { DeleteAudio } from "./delete-audio";
import { pause, positionNow, setSpeed, togglePlaying, usePlayer } from "./player";
import { PlayerSlider } from "./player-slider";
import { nextSpeed, speedText } from "./speeds";

const TIME = "w-10 shrink-0 text-caption text-muted tabular-nums";

interface PlayerBarProps {
  meeting: Meeting;
  /** Moves the sound, and the list with it. */
  onSeek: (ms: number) => void;
}

/** The recording of the meeting: play, where it is, how fast, and the way to delete it. */
export function PlayerBar({ meeting, onSeek }: PlayerBarProps) {
  const state = usePlayer();
  const [asking, setAsking] = useState(false);
  const { playing, durationMs, speed } = state;
  const positionMs = positionNow(state);
  const ask = () => {
    // It would be odd to go on hearing what is about to be deleted.
    pause();
    setAsking(true);
  };
  const actions = () => [[{ id: "delete-audio", label: "Delete Audio…", icon: <Trash2 />, danger: true, run: ask }]];
  return (
    <div
      role="group"
      aria-label="Recording"
      className="pointer-events-auto flex h-10 w-full max-w-md items-center gap-2 rounded-full border border-line bg-raised px-1.5 shadow-pop"
    >
      <Tooltip content={playing ? "Pause" : "Play"} shortcut="Space">
        <button
          type="button"
          aria-label={playing ? "Pause" : "Play"}
          onClick={togglePlaying}
          className="flex size-7 shrink-0 items-center justify-center rounded-full bg-accent-solid text-white transition-colors hover:bg-accent-solid-hover active:opacity-85 [&_svg]:size-3.5 [&_svg]:fill-current"
        >
          {playing ? <Pause aria-hidden /> : <Play aria-hidden className="translate-x-px" />}
        </button>
      </Tooltip>
      <time className={`${TIME} text-right`}>{clock(positionMs)}</time>
      <PlayerSlider positionMs={positionMs} durationMs={durationMs} onSeek={onSeek} />
      <time className={TIME}>{clock(durationMs)}</time>
      <Tooltip content="Speed">
        <Button
          variant="ghost"
          size="sm"
          aria-label={`Speed, ${speed} times`}
          onClick={() => setSpeed(nextSpeed(speed))}
          className="w-11 rounded-full px-0 tabular-nums"
        >
          {speedText(speed)}
        </Button>
      </Tooltip>
      <ActionMenu
        groups={actions}
        side="top"
        trigger={
          <IconButton label="More about the audio" className="size-7 rounded-full">
            <Ellipsis />
          </IconButton>
        }
      />
      {asking && <DeleteAudio meeting={meeting} onClose={() => setAsking(false)} />}
    </div>
  );
}
