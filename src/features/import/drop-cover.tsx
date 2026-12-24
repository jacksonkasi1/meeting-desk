import { useImports } from "@/stores/imports";

/** Tints the window while files are dragged over it. The page stays in view. */
export function DropCover() {
  const over = useImports((s) => s.over);
  if (!over) return null;
  return (
    <div
      role="status"
      className="pointer-events-none fixed inset-0 z-70 flex items-center justify-center bg-accent/10 animate-fade-in"
    >
      <p className="rounded-full bg-raised px-5 py-2.5 font-medium text-accent-text shadow-pop">
        Drop audio to add it
      </p>
    </div>
  );
}
