import { Zap } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { bytes, memory } from "@/lib/format";
import type { ModelDescriptor } from "@/types";
import { compactAccuracy, compactLanguages, modelBytes, speedRating } from "./model-facts";

/** The same places in every row once there is room, so that a list reads down as well as across. */
const LANGUAGES = "@2xl:w-28";
const SPEED = "@2xl:w-20";

/** The one sign with a colour: how fast is seen before it is read. */
const SPEED_TONE = { 1: "text-speed-slow", 2: "text-speed-fast", 3: "text-speed-very-fast" } as const;

/** What sets one model apart from the next, in one quiet line. The size has its own column. */
export function Ratings({ model }: { model: ModelDescriptor }) {
  if (model.purpose === "summary") {
    return (
      <Facts>
        <Fact label="Memory it uses" value={`${memory(model.memoryBytes)} memory`} numeric />
      </Facts>
    );
  }
  if (model.purpose !== "speech_to_text") {
    return (
      <Facts>
        <Fact label="Languages" value={model.purpose === "search" ? compactLanguages(model) : "Any language"} />
      </Facts>
    );
  }
  const speed = speedRating(model);
  const accuracy = compactAccuracy(model);
  return (
    <Facts>
      <Fact label="Languages" value={compactLanguages(model)} className={LANGUAGES} />
      {speed && (
        <Fact
          label="Speed"
          value={capitalize(speed.word)}
          className={SPEED}
          sign={<Zap aria-hidden strokeWidth={1.75} className={cn("size-3 shrink-0 fill-current", speed.level && SPEED_TONE[speed.level])} />}
        />
      )}
      {accuracy && <Fact label="Accuracy" value={accuracy} numeric />}
    </Facts>
  );
}

/** What it takes to download, in figures that stand under each other. */
export function ModelSize({ model, className }: { model: ModelDescriptor; className?: string }) {
  return (
    <span title="Download size" className={cn("text-label whitespace-nowrap text-muted tabular-nums", className)}>
      {bytes(modelBytes(model))}
    </span>
  );
}

function Facts({ children }: { children: ReactNode }) {
  return <div className="flex flex-wrap items-center gap-x-4 gap-y-0.5 text-caption text-muted">{children}</div>;
}

interface FactProps {
  /** Said when the pointer rests on it. */
  label: string;
  value: string;
  numeric?: boolean;
  /** A small sign before it. */
  sign?: ReactNode;
  className?: string;
}

function Fact({ label, value, numeric, sign, className }: FactProps) {
  return (
    <span title={label} className={cn("inline-flex items-center gap-1 whitespace-nowrap", numeric && "tabular-nums", className)}>
      {sign}
      {value}
    </span>
  );
}

function capitalize(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}
