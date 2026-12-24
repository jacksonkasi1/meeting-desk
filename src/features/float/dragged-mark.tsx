import { MicIcon } from "./icons";

/** The control while it follows the pointer. */
export function DraggedMark() {
  return (
    <div className="flex size-float-button items-center justify-center rounded-full border border-float-line bg-float text-float-ink [&_svg]:size-4">
      <MicIcon />
      <span className="sr-only">Moving. Let go to place it.</span>
    </div>
  );
}
