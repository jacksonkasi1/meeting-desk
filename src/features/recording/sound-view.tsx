import { COLUMN } from "@/components/page";
import { Waveform } from "./waveform";

/** Takes the place of the words when there are none to show. */
export function SoundView({ message }: { message: string }) {
  return (
    <div className="gutter h-full overflow-y-auto">
      <div className={`${COLUMN} flex min-h-full flex-col items-center justify-center gap-6 pt-6 pb-20`}>
        <Waveform className="h-28 w-full" />
        <p role="status" className="max-w-md text-center text-muted">
          {message}
        </p>
      </div>
    </div>
  );
}
