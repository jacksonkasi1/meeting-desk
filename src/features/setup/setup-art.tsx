import { ArrowRight } from "lucide-react";
import { AppIcon } from "@/components/app-icon";
import { cn } from "@/lib/cn";

const BARS = ["h-3", "h-6", "h-9", "h-5", "h-8", "h-4", "h-7", "h-3"];
const LINES = ["w-4/5", "w-full", "w-3/5"];

/** What the app does, without words: a voice on one side, lines of text on the other. */
export function SetupArt({ className }: { className?: string }) {
  return (
    <div aria-hidden className={cn("flex items-center gap-4 rounded-card bg-accent-soft px-5 py-4", className)}>
      <AppIcon className="size-10 shrink-0 animate-pop-in" />
      <div className="flex h-9 shrink-0 items-center gap-1">
        {BARS.map((height, index) => (
          <span key={index} className={cn("w-1 rounded-full bg-accent", height)} />
        ))}
      </div>
      <ArrowRight className="size-4 shrink-0 text-accent-text" />
      <div className="min-w-0 flex-1 space-y-1.5">
        {LINES.map((width) => (
          <span key={width} className={cn("block h-1.5 rounded-full bg-accent/25", width)} />
        ))}
      </div>
    </div>
  );
}
