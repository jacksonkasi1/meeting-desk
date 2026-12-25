import { cn } from "@/lib/cn";
import type { Folder } from "@/types";
import { FOLDER_COLORS, FOLDER_ICONS } from "./folder-look";

type Look = Pick<Folder, "icon" | "color">;

interface LookFieldsProps {
  look: Look;
  onChange: (look: Look) => void;
}

const HEADING = "pb-2 text-caption text-muted";

/** The pictures a folder can have, then its colours in one row. A click chooses. */
export function LookFields({ look, onChange }: LookFieldsProps) {
  const tint = FOLDER_COLORS.find((c) => c.id === look.color)?.text;
  return (
    <>
      <h3 id="folder-icons" className={HEADING}>Icon</h3>
      <div role="group" aria-labelledby="folder-icons" className="grid grid-cols-6 gap-1 pb-5">
        {FOLDER_ICONS.map(({ id, label, icon: Icon }) => (
          <button
            key={id}
            type="button"
            aria-label={label}
            title={label}
            aria-pressed={id === look.icon}
            onClick={() => onChange({ ...look, icon: id })}
            className={cn(
              "flex h-9.5 items-center justify-center rounded-card border border-transparent transition-colors hover:bg-hover aria-pressed:border-line-strong aria-pressed:bg-hover",
              id === look.icon && tint,
            )}
          >
            <Icon aria-hidden strokeWidth={1.75} className="size-4.5" />
          </button>
        ))}
      </div>
      <h3 id="folder-colors" className={HEADING}>Color</h3>
      <div role="group" aria-labelledby="folder-colors" className="flex items-center justify-between gap-1">
        {FOLDER_COLORS.map((option) => (
          <button
            key={option.id}
            type="button"
            aria-label={option.label}
            title={option.label}
            aria-pressed={option.id === look.color}
            onClick={() => onChange({ ...look, color: option.id })}
            className="flex size-8 items-center justify-center rounded-full border-2 border-transparent transition-colors aria-pressed:border-ink"
          >
            <span aria-hidden className={cn("size-4.5 rounded-full", option.fill)} />
          </button>
        ))}
      </div>
    </>
  );
}
