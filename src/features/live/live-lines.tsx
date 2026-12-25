import { type CSSProperties, memo, useLayoutEffect, useMemo, useRef } from "react";
import { CopyButton } from "@/components/ui/copy-button";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/cn";
import { PassageTime } from "@/features/transcript/passage-time";
import type { LiveLine } from "@/types";
import { groupLiveLines, type LiveBlock, type LiveGroup, sameGroup, textOfBlock } from "./group-live-lines";
import { describeLiveSpeaker, GUESS_HINT } from "./live-speakers";

interface LiveLinesProps {
  lines: LiveLine[];
  /** The time a source just led to. */
  markedMs?: number | null;
}

/** Live lines grouped by guessed speaker, or plain paragraphs when unknown. */
export const LiveLines = memo(function LiveLines({ lines, markedMs = null }: LiveLinesProps) {
  const groups = useMemo(() => groupLiveLines(lines), [lines]);
  return <LiveGroups groups={groups} markedMs={markedMs} />;
});

interface LiveGroupsProps {
  /** All of them, or the ones to draw. */
  groups: LiveGroup[];
  markedMs?: number | null;
}

export const LiveGroups = memo(function LiveGroups({ groups, markedMs = null }: LiveGroupsProps) {
  const marked =
    markedMs === null
      ? undefined
      : groups.flatMap(({ blocks }) => blocks).findLast(({ startMs }) => startMs <= markedMs)?.key;
  return (
    <ul aria-label="Spoken so far" className="space-y-5">
      {groups.map((group) => (
        <GroupRow
          key={group.key}
          group={group}
          marked={group.blocks.some(({ key }) => key === marked) ? marked : undefined}
        />
      ))}
    </ul>
  );
});

interface GroupRowProps {
  group: LiveGroup;
  /** The key of the block a source led to. */
  marked?: string;
}

const GroupRow = memo(function GroupRow({ group, marked }: GroupRowProps) {
  const speaker = group.speaker ? describeLiveSpeaker(group.speaker) : null;
  if (!speaker) {
    const block = group.blocks[0];
    if (!block) return null;
    return (
      <li data-start-ms={block.startMs} data-block={block.key} className={BLOCK}>
        <span className="w-12 shrink-0 pt-0.5">
          <PassageTime ms={block.startMs} />
        </span>
        <BlockText block={block} background={null} marked={block.key === marked} />
        <BlockCopy block={block} />
      </li>
    );
  }
  return (
    <li>
      <div className="mb-1 flex h-6 items-center gap-2 pl-1.5">
        <Tooltip content={GUESS_HINT} side="top">
          <span className="truncate text-label font-semibold" style={{ color: speaker.color }}>
            {speaker.name}
          </span>
        </Tooltip>
        {group.blocks[0] && <PassageTime ms={group.blocks[0].startMs} />}
        {group.hasUnsettled && (
          <span
            role="img"
            aria-label="Speaking now"
            className="size-1.5 shrink-0 rounded-full bg-accent animate-soft-pulse"
          />
        )}
      </div>
      <div className="space-y-1">
        {group.blocks.map((block) => (
          <div key={block.key} data-start-ms={block.startMs} data-block={block.key} className={BLOCK}>
            <BlockText block={block} background={speaker.background} marked={block.key === marked} />
            <BlockCopy block={block} />
          </div>
        ))}
      </div>
    </li>
  );
}, (before, after) => before.marked === after.marked && sameGroup(before.group, after.group));

const BLOCK = "group/block flex items-start gap-2";

function BlockCopy({ block }: { block: LiveBlock }) {
  return (
    <CopyButton
      text={() => textOfBlock(block)}
      label="Copy text"
      className="mt-1 size-titlebar shrink-0 text-muted opacity-0 group-hover/block:opacity-100 focus-visible:opacity-100"
    />
  );
}

interface BlockTextProps {
  block: LiveBlock;
  background: CSSProperties | null;
  marked: boolean;
}

function BlockText({ block, background, marked }: BlockTextProps) {
  const ref = useRef<HTMLParagraphElement>(null);

  // A guess can get shorter as it is corrected. Keep its height until settled so nearby blocks stay still.
  useLayoutEffect(() => {
    const element = ref.current;
    if (element) element.style.minHeight = block.hasUnsettled ? `${element.offsetHeight}px` : "";
  }, [block.lines, block.hasUnsettled]);

  return (
    <p
      ref={ref}
      data-selectable
      className={cn(
        "min-w-0 max-w-2xl rounded-card text-reading break-words text-ink ring-accent/45 transition-shadow",
        background ? "px-3 py-2" : "",
        // Who speaks now, where a voice was told apart. Plain words get no such mark.
        background && block.hasUnsettled && "ring-1",
        marked && "bg-accent-soft",
      )}
      style={marked ? undefined : (background ?? undefined)}
    >
      {block.lines.map((line, index) => (
        <span
          key={line.id}
          className={cn("transition-colors", !line.settled && "text-muted")}
        >
          {index > 0 ? " " : ""}
          {line.text}
        </span>
      ))}
    </p>
  );
}
