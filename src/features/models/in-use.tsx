import { Check } from "lucide-react";

interface InUseProps {
  /** Chosen, but something else does its work for now. */
  resting?: boolean;
}

/** In place of the button of what is chosen. */
export function InUse({ resting }: InUseProps) {
  return (
    <span className="inline-flex h-8 items-center gap-1.5 px-2 text-label font-medium text-accent-text">
      <Check aria-hidden className="size-3.5" /> {resting ? "Selected" : "In Use"}
    </span>
  );
}
