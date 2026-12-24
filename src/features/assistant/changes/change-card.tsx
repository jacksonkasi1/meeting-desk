import { ChevronRight } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { ErrorNote } from "@/components/ui/note";
import { cn } from "@/lib/cn";
import { useInView } from "@/stores/assistant-state";
import { useShownProposal } from "@/stores/proposals";
import type { AssistantChange } from "@/types";
import { ChangeBody } from "./change-body";
import { ChangeButtons } from "./change-buttons";
import { describe } from "./describe";
import { ShownInPage } from "./shown-in-page";
import type { ChangeWork } from "./use-changes";

interface ChangeCardProps {
  messageId: string;
  change: AssistantChange;
  work: ChangeWork;
}

/** One proposed change: what it is, before and after, and the decision. */
export function ChangeCard({ messageId, change, work }: ChangeCardProps) {
  const { what, state } = change;
  const seen = useInView();
  const shown = useShownProposal(messageId, change.id);
  const [again, setAgain] = useState(false);
  const decided = state !== "proposed";
  const box = useRef<HTMLElement>(null);
  useEffect(() => {
    // The button that was pressed is gone; the keyboard stays in the card.
    if (decided && work.decidedHere && document.activeElement === document.body) {
      box.current?.querySelector("button")?.focus();
    }
  }, [decided, work.decidedHere]);
  if (what.kind === "open") return null;
  if (shown && !decided) return <ShownInPage what={what} onShow={shown.reveal} />;
  const { icon: Icon, title, where } = describe(what);
  // Not worth saying about the meeting beside it.
  const elsewhere = where && !("meetingId" in what && what.meetingId === seen?.focus.meetingId);
  const heading = (
    <>
      <Icon aria-hidden strokeWidth={1.75} className="size-4 shrink-0 text-muted" />
      <span className="shrink-0 font-medium">{title}</span>
      {elsewhere && <span className="min-w-0 truncate text-muted">{where}</span>}
    </>
  );
  return (
    <section ref={box} aria-label={title} className="rounded-card bg-subtle p-3 text-label">
      {decided ? (
        <button
          type="button"
          aria-expanded={again}
          onClick={() => setAgain(!again)}
          className="flex w-full items-center gap-2 rounded-control text-left"
        >
          {heading}
          <ChevronRight
            aria-hidden
            className={cn("ml-auto size-3.5 shrink-0 text-muted transition-transform", again && "rotate-90")}
          />
        </button>
      ) : (
        <h3 className="flex items-center gap-2">{heading}</h3>
      )}
      {(!decided || again) && (
        <div className="mt-2.5">
          <ChangeBody what={what} skip={work.skip} onSkip={decided ? undefined : work.onSkip} />
        </div>
      )}
      {work.error && <ErrorNote error={work.error} className="mt-2.5 px-2.5 py-2" />}
      <ChangeButtons messageId={messageId} change={change} work={work} />
    </section>
  );
}
