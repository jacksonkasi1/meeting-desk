import { Dialog } from "@/components/ui/dialog";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { Folder } from "@/types";
import { LookFields } from "./look-fields";

/** Chooses the picture and colour of a folder. Every click takes effect at once. */
export function FolderLookDialog({ folder: { id, name, icon, color }, onClose }: { folder: Folder; onClose: () => void }) {
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={`Icon of “${name}”`} className="max-w-sm">
      <LookFields
        look={{ icon, color }}
        onChange={(look) => void attempt(() => api.setFolderLook(id, look.icon, look.color))}
      />
    </Dialog>
  );
}
