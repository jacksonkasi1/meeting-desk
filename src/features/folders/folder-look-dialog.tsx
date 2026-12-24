import { Check } from "lucide-react";
import { Dialog } from "@/components/ui/dialog";
import { cn } from "@/lib/cn";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { Folder } from "@/types";
import { FOLDER_COLORS, FOLDER_ICONS } from "./folder-look";

/** Chooses the picture and colour of a folder. Every click takes effect at once. */
export function FolderLookDialog({ folder: { id, name, icon, color }, onClose }: { folder: Folder; onClose: () => void }) {
  const save = (look: Partial<Pick<Folder, "icon" | "color">>) =>
    void attempt(() => api.setFolderLook(id, look.icon ?? icon, look.color ?? color));
  const tint = FOLDER_COLORS.find((c) => c.id === color)?.text;
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={`Icon of “${name}”`}>
      <div role="group" aria-label="Color" className="flex flex-wrap gap-2 pb-5">
        {FOLDER_COLORS.map((option) => (
          <button
            key={option.id}
            type="button"
            aria-label={option.label}
            aria-pressed={option.id === color}
            onClick={() => save({ color: option.id })}
            className={cn("flex size-7 items-center justify-center rounded-full text-raised", option.fill)}
          >
            {option.id === color && <Check aria-hidden strokeWidth={3} className="size-3.5" />}
          </button>
        ))}
      </div>
      <div role="group" aria-label="Icon" className="grid grid-cols-8 gap-1">
        {FOLDER_ICONS.map(({ id: option, label, icon: Icon }) => (
          <button
            key={option}
            type="button"
            aria-label={label}
            title={label}
            aria-pressed={option === icon}
            onClick={() => save({ icon: option })}
            className={cn(
              "flex h-10 items-center justify-center rounded-control transition-colors hover:bg-hover aria-pressed:bg-press",
              tint,
            )}
          >
            <Icon aria-hidden strokeWidth={1.75} className="size-4.5" />
          </button>
        ))}
      </div>
    </Dialog>
  );
}
