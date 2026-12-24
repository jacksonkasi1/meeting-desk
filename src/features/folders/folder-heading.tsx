import { Ellipsis } from "lucide-react";
import { useState } from "react";
import { InlineName } from "@/components/inline-name";
import { ActionMenu } from "@/components/ui/action-menu";
import { IconButton } from "@/components/ui/icon-button";
import { api } from "@/services/api";
import type { Folder } from "@/types";
import { folderActions } from "./folder-actions";
import { FolderDialogs, type FolderQuestion } from "./folder-dialogs";
import { FolderGlyph } from "./folder-glyph";

/** The title of the page of a folder, with what can be done with it. */
export function FolderHeading({ folder, onLeave }: { folder: Folder; onLeave: () => void }) {
  const [asking, setAsking] = useState<FolderQuestion | null>(null);
  const close = () => setAsking(null);
  return (
    <div className="flex min-w-0 items-center gap-2.5">
      <FolderGlyph folder={folder} className="size-5" />
      {asking === "rename" ? (
        <InlineName
          label="Folder name"
          value={folder.name}
          onSave={(name) => api.renameFolder(folder.id, name)}
          onClose={close}
          className="text-title font-semibold"
        />
      ) : (
        <h1 onDoubleClick={() => setAsking("rename")} className="min-w-0 truncate text-title font-semibold tracking-tight">
          {folder.name}
        </h1>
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
      <FolderDialogs asking={asking} folder={folder} onDeleted={onLeave} onClose={close} />
    </div>
  );
}
