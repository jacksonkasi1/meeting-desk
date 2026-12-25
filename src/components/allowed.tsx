import { Check } from "lucide-react";

/** In place of the button, once macOS allows it. */
export function Allowed() {
  return (
    <span className="flex animate-fade-in items-center gap-1.5 text-label text-muted">
      <Check aria-hidden className="size-4 text-accent-text" /> Allowed
    </span>
  );
}
