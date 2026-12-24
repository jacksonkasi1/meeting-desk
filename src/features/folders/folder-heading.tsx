import { ChevronLeft, Ellipsis } from "lucide-react";
import { useState } from "react";
import { InlineName } from "@/components/inline-name";
import { ActionMenu } from "@/components/ui/action-menu";
import { IconButton } from "@/components/ui/icon-button";
import { api } from "@/services/api";
import type { Folder } from "@/types";
import { folderActions } from "./folder-actions";
import { DeleteFolder, type FolderQuestion } from "./folder-dialogs";

/** The name of the open folder, with the way back to the others. */
export function FolderHeading({ folder, onLeave }: { folder: Folder; onLeave: () => void }) {
  const [asking, setAsking] = useState<FolderQuestion | null>(null);
  const close = () => setAsking(null);
  return (
    <div className="mb-3 -ml-2 flex items-center gap-1">
      <IconButton label="All folders" onClick={onLeave}>
        <ChevronLeft />
      </IconButton>
      {asking === "rename" ? (
        <div className="min-w-0 flex-1 px-1.5">
          <InlineName
            label="Folder name"
            value={folder.name}
            onSave={(name) => api.renameFolder(folder.id, name)}
            onClose={close}
            className="text-heading"
          />
        </div>
      ) : (
        <h2 onDoubleClick={() => setAsking("rename")} className="min-w-0 truncate text-heading font-semibold">
          {folder.name}
        </h2>
      )}
      <ActionMenu
        align="start"
        groups={() => folderActions(setAsking)}
        trigger={
          <IconButton label={`More actions for folder ${folder.name}`} hint="More actions">
            <Ellipsis />
          </IconButton>
        }
      />
      {asking === "delete" && <DeleteFolder folder={folder} onDeleted={onLeave} onClose={close} />}
    </div>
  );
}
