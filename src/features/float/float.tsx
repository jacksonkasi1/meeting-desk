import { type MouseEvent, type RefObject, useRef } from "react";
import { cn } from "@/lib/cn";
import { float } from "@/services/float";
import type { FloatStatus } from "@/types";
import { Busy } from "./busy";
import { Buttons } from "./buttons";
import { CallBar } from "./call-bar";
import { CallCard } from "./call-card";
import { DictationView } from "./dictation-view";
import { DraggedMark } from "./dragged-mark";
import { LearnBar } from "./learn-bar";
import { Pill } from "./pill";
import { ORIGIN, standing } from "./places";
import { tell } from "./tell";
import { useDrag } from "./use-drag";
import { useFloat } from "./use-float";
import { usePointer } from "./use-pointer";

/** The floating control: all there is in the window `float`. */
export function Float() {
  const shown = useFloat();
  const stage = useRef<HTMLDivElement>(null);
  const pointed = usePointer(shown?.status.form);
  const form = shown?.status.form;
  const drag = useDrag(form === "rest" || form === "open" || form === "call" || form === "learn" || form === "live");
  if (!shown) return null;
  const { status, leaving } = shown;
  const { place } = status;
  const onContextMenu = (event: MouseEvent) => {
    event.preventDefault();
    const onNotetaker = event.target instanceof Element && event.target.closest("[data-menu=notetaker]");
    tell(float.menu(onNotetaker ? "notetaker" : null));
  };
  return (
    <div
      ref={stage}
      {...drag}
      onContextMenu={onContextMenu}
      className={cn("fixed inset-0 flex p-float-edge", standing(status.form, place))}
    >
      <div
        data-leaving={leaving || undefined}
        className={cn(
          "flex max-w-full transition duration-150 data-leaving:scale-90 data-leaving:opacity-0",
          ORIGIN[place],
        )}
      >
        <Form status={status} pointed={leaving ? null : pointed} stage={stage} />
      </div>
    </div>
  );
}

interface FormProps {
  status: FloatStatus;
  pointed: string | null;
  stage: RefObject<HTMLDivElement | null>;
}

function Form({ status, pointed, stage }: FormProps) {
  const { form, place, dictation, recording, call, learn } = status;
  switch (form) {
    case "rest":
      return <Pill place={place} recording={recording} call={call} />;
    case "dragged":
      return <DraggedMark />;
    case "open":
      return (
        <div className={cn("animate-float-in", ORIGIN[place])}>
          <Buttons status={status} pointed={pointed} />
        </div>
      );
    case "call":
      return call && <CallBar key={call.id} place={place} notice={call} pointed={pointed} />;
    case "learn":
      return learn && <LearnBar place={place} offer={learn} pointed={pointed} />;
    case "busy":
      return <Busy place={place} />;
    case "live":
    case "card":
      if (call && dictation.phase === "idle") {
        return <CallCard key={call.id} place={place} notice={call} pointed={pointed} stage={stage} />;
      }
      return (
        <DictationView key={"id" in dictation ? dictation.id : 0} status={status} pointed={pointed} stage={stage} />
      );
  }
}
