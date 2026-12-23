import { memo, useLayoutEffect, useRef } from "react";
import { cn } from "@/lib/cn";
import { clock } from "@/lib/format";
import type { LiveLine } from "@/types";

/** Time and words. There are no speakers until the recording has ended. */
export const LiveLines = memo(function LiveLines({ lines }: { lines: LiveLine[] }) {
  return (
    <ul aria-label="Spoken so far">
      {lines.map((line) => (
        <Row key={line.id} line={line} />
      ))}
    </ul>
  );
});

const Row = memo(function Row({ line: { startMs, text, settled } }: { line: LiveLine }) {
  const ref = useRef<HTMLParagraphElement>(null);

  // A guess can get shorter as it is corrected. Keep its height until it is
  // final, so the lines around it stay still.
  useLayoutEffect(() => {
    const element = ref.current;
    if (element) element.style.minHeight = settled ? "" : `${element.offsetHeight}px`;
  }, [text, settled]);

  return (
    <li className="flex gap-4 py-2">
      <time className="w-12 shrink-0 pt-1 text-caption text-muted tabular-nums">{clock(startMs)}</time>
      <p
        ref={ref}
        data-selectable
        className={cn("min-w-0 flex-1 text-reading break-words", !settled && "text-muted")}
      >
        {text}
      </p>
    </li>
  );
});
