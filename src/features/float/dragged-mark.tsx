import { Mic } from "lucide-react";

/** The control while it follows the pointer. */
export function DraggedMark() {
  return (
    <div className="flex size-float-button items-center justify-center rounded-full border border-float-line bg-float text-float-ink">
      <Mic aria-hidden className="size-4" />
      <span className="sr-only">Moving. Let go to place it.</span>
    </div>
  );
}
