import { type ReactNode, type Ref, useLayoutEffect, useRef } from "react";

interface SpokenWordsProps {
  settled: string;
  /** May still change, so it is fainter. */
  partial: string;
  /** Instead of words that are not there yet. */
  notice?: ReactNode;
  listening: boolean;
  ref?: Ref<HTMLDivElement>;
}

/** Closer than about a line to the end counts as being there. */
const NEAR = 16;

/** What was heard. It follows the newest words unless a person scrolled up. */
export function SpokenWords({ settled, partial, notice, listening, ref }: SpokenWordsProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);
  useLayoutEffect(() => {
    const element = scroller.current;
    if (element && pinned.current) element.scrollTop = element.scrollHeight;
  }, [settled, partial]);
  const onScroll = () => {
    const element = scroller.current;
    if (element) pinned.current = element.scrollHeight - element.scrollTop - element.clientHeight <= NEAR;
  };
  return (
    <div className="dictation-words">
      <div>
        <div ref={ref}>
          <div ref={scroller} onScroll={onScroll} className="dictation-scroll">
            <p dir="auto">
              {notice && <span className="text-float-muted">{notice}</span>}
              {settled}
              {settled && partial && " "}
              {partial && <span className="opacity-60">{partial}</span>}
              {listening && !notice && <span aria-hidden className="dictation-caret" />}
            </p>
          </div>
        </div>
      </div>
    </div>
  );
}
