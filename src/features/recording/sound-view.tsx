import { COLUMN } from "@/components/page";
import { cn } from "@/lib/cn";
import { Waveform } from "./waveform";

/** Takes the place of the words when there are none to show. */
export function SoundView({ message }: { message: string }) {
  return (
    <div className="gutter min-h-0 flex-1 overflow-y-auto">
      <div className={cn(COLUMN, "flex min-h-full flex-col items-center justify-center gap-6 py-6")}>
        <Waveform className="h-28 w-full" />
        <p role="status" className="max-w-md text-center text-muted">
          {message}
        </p>
      </div>
    </div>
  );
}
