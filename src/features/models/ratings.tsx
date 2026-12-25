import { Globe, HardDrive, MemoryStick, Target, Zap } from "lucide-react";
import { cn } from "@/lib/cn";
import { bytes, memory } from "@/lib/format";
import type { ModelDescriptor } from "@/types";
import { compactAccuracy, compactLanguages, modelBytes, speedRating } from "./model-facts";

/** Scannable one-line model comparison metrics using meaningful icons. */
export function Ratings({ model }: { model: ModelDescriptor }) {
  const speed = speedRating(model);
  const accuracy = compactAccuracy(model);
  const size = bytes(modelBytes(model));

  if (model.purpose === "summary") {
    return (
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-caption text-muted">
        <Metric icon={HardDrive} label="Download size" value={size} numeric />
        <Metric icon={MemoryStick} label="Memory it uses" value={`${memory(model.memoryBytes)} memory`} numeric />
      </div>
    );
  }
  if (model.purpose !== "speech_to_text") {
    return (
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-caption text-muted">
        <Metric icon={Globe} label="Languages" value={model.purpose === "search" ? compactLanguages(model) : "Any language"} />
        <Metric icon={HardDrive} label="Size" value={size} numeric />
      </div>
    );
  }

  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-caption text-muted">
      <Metric icon={Globe} label="Languages" value={compactLanguages(model)} />
      {speed && (
        <Metric
          icon={Zap}
          label="Speed"
          value={capitalize(speed.word)}
          iconClassName={speedTone(speed.level)}
          filledIcon
        />
      )}
      {accuracy && <Metric icon={Target} label="Accuracy" value={accuracy} numeric />}
      <Metric icon={HardDrive} label="Download size" value={size} numeric />
    </div>
  );
}

function speedTone(level: 1 | 2 | 3 | null): string {
  if (level === 3) return "text-speed-very-fast";
  if (level === 2) return "text-speed-fast";
  if (level === 1) return "text-speed-slow";
  return "text-muted/80";
}

function Metric({
  icon: Icon,
  label,
  value,
  numeric,
  iconClassName,
  filledIcon,
}: {
  icon: typeof Globe;
  label: string;
  value: string;
  numeric?: boolean;
  iconClassName?: string;
  filledIcon?: boolean;
}) {
  return (
    <span title={label} className="inline-flex items-center gap-1.5 whitespace-nowrap">
      <Icon
        aria-hidden
        strokeWidth={1.75}
        className={cn(
          "size-3.5 shrink-0",
          iconClassName ?? "text-muted/80",
          filledIcon && "fill-current",
        )}
      />
      <span className={numeric ? "tabular-nums" : undefined}>{value}</span>
    </span>
  );
}

function capitalize(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}
