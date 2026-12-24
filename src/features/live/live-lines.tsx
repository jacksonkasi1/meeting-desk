import { type CSSProperties, memo, useLayoutEffect, useMemo, useRef } from "react";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/cn";
import { clock } from "@/lib/format";
import type { LiveLine } from "@/types";
import { groupLiveLines, type LiveBlock, type LiveGroup, sameGroup } from "./group-live-lines";
import { describeLiveSpeaker, GUESS_HINT } from "./live-speakers";

/** Live lines grouped by guessed speaker, or plain paragraphs when unknown. */
export const LiveLines = memo(function LiveLines({ lines }: { lines: LiveLine[] }) {
  const groups = useMemo(() => groupLiveLines(lines), [lines]);
  return (
    <ul aria-label="Spoken so far" className="space-y-4">
      {groups.map((group) => (
        <GroupRow key={group.key} group={group} />
      ))}
    </ul>
  );
});

const GroupRow = memo(function GroupRow({ group }: { group: LiveGroup }) {
  const speaker = group.speaker ? describeLiveSpeaker(group.speaker) : null;
  if (!speaker) {
    const block = group.blocks[0];
    if (!block) return null;
    return (
      <li data-start-ms={block.startMs} className="group/block flex items-start gap-2">
        <BlockTime ms={block.startMs} />
        <BlockText block={block} background={null} />
      </li>
    );
  }
  return (
    <li className="space-y-1.5">
      <div className="flex items-center gap-2 pl-14">
        <Tooltip content={GUESS_HINT} side="top">
          <span className="truncate text-label font-semibold" style={{ color: speaker.color }}>
            {speaker.name}
          </span>
        </Tooltip>
        {group.hasUnsettled && (
          <span
            role="img"
            aria-label="Speaking now"
            className="size-1.5 shrink-0 rounded-full bg-accent animate-soft-pulse"
          />
        )}
      </div>
      <div className="space-y-1.5">
        {group.blocks.map((block) => (
          <div key={block.key} data-start-ms={block.startMs} className="group/block flex items-start gap-2">
            <BlockTime ms={block.startMs} />
            <BlockText block={block} background={speaker.background} />
          </div>
        ))}
      </div>
    </li>
  );
}, (before, after) => sameGroup(before.group, after.group));

function BlockTime({ ms }: { ms: number }) {
  return (
    <time className="w-12 shrink-0 pt-2.5 text-caption text-muted tabular-nums opacity-0 transition-opacity group-hover/block:opacity-100 group-focus-within/block:opacity-100">
      {clock(ms)}
    </time>
  );
}

interface BlockTextProps {
  block: LiveBlock;
  background: CSSProperties | null;
}

function BlockText({ block, background }: BlockTextProps) {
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
        "min-w-0 max-w-2xl rounded-card text-reading break-words text-ink",
        background ? "px-4 py-2.5" : "py-1",
      )}
      style={background ?? undefined}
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
