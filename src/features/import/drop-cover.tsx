import type { CSSProperties } from "react";
import { cn } from "@/lib/cn";
import { windowLabel } from "@/services/window-label";
import { type Box, type Drag, useImports } from "@/stores/imports";

const at = ({ left, top, width, height }: Box): CSSProperties => ({ left, top, width, height });

const sentence = (parts: string[]) => {
  const text = parts.join(" and ");
  return text.charAt(0).toUpperCase() + text.slice(1);
};

/** What letting go will do. */
function promise({ kinds, place }: Drag): string {
  const sound = kinds.includes("audio") && windowLabel() === "main";
  const other = kinds.some((kind) => kind !== "audio" && kind !== "unsupported");
  if (!sound && !other) {
    return kinds.includes("audio") ? "Drop sound and video on the main window" : "This can't be added";
  }
  if (!sound && place === "window") return "Open a meeting first to add this to its notes";
  return sentence([
    ...(other && place !== "window" ? [place === "notes" ? "add to notes" : "add to this meeting's notes"] : []),
    ...(sound ? ["import sound or video"] : []),
  ]);
}

/** Says what will happen to files dragged over the window. The page stays in view. */
export function DropCover() {
  const drag = useImports((s) => s.drag);
  if (!drag) return null;
  const { area, line } = drag;
  return (
    <>
      <div
        role="status"
        style={area && at(area)}
        className={cn(
          "pointer-events-none fixed z-70 flex justify-center bg-accent/10 animate-fade-in",
          area ? "items-end rounded-card pb-6" : "inset-0 items-center",
        )}
      >
        <p className="rounded-full bg-raised px-5 py-2.5 font-medium text-accent-text shadow-pop">{promise(drag)}</p>
      </div>
      {line && <div aria-hidden style={at(line)} className="pointer-events-none fixed z-70 rounded-full bg-accent" />}
    </>
  );
}
