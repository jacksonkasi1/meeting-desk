import { cn } from "@/lib/cn";
import type { FloatPlace } from "@/types";
import { ORIGIN } from "./places";

/** The words are on their way. As large as a button, because nothing is asked of anybody. */
export function Busy({ place }: { place: FloatPlace }) {
  return (
    <div
      role="status"
      aria-label="Writing your words"
      className={cn(
        "flex size-float-button items-center justify-center rounded-full border border-float-line bg-float animate-float-in",
        ORIGIN[place],
      )}
    >
      <span
        aria-hidden
        className="size-3.5 animate-spin rounded-full border-2 border-float-raised border-t-float-accent motion-reduce:animate-none"
      />
    </div>
  );
}
