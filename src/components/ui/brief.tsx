import { Check } from "lucide-react";
import { useBrief } from "@/stores/brief";

/** One small word at the bottom, above what can be pressed there. The next takes its place. */
export function Brief() {
  const brief = useBrief((s) => s.brief);
  return (
    <div
      aria-live="polite"
      data-brief
      className="pointer-events-none fixed inset-x-0 bottom-notice z-60 flex justify-center"
    >
      {brief && (
        <p
          key={brief.id}
          className="flex items-center gap-1.5 rounded-full bg-ink py-1.5 pr-3.5 pl-2.5 text-label font-medium text-canvas shadow-pop animate-rise-in"
        >
          <Check aria-hidden className="size-4" />
          {brief.message}
        </p>
      )}
    </div>
  );
}
