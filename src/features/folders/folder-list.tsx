import { Folder as FolderIcon, FolderPlus } from "lucide-react";
import { useState } from "react";
import { EmptyState } from "@/components/empty-state";
import { IconTile } from "@/components/icon-tile";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { plural } from "@/lib/format";
import { ROW, ROW_BUTTON } from "@/lib/row-styles";
import { useFolders } from "@/stores/folders";
import type { Folder } from "@/types";
import { FolderMenu } from "./folder-menu";
import { NewFolder } from "./new-folder";

export function FolderList({ onOpen }: { onOpen: (id: string) => void }) {
  const { folders, error, load } = useFolders();
  const [creating, setCreating] = useState(false);
  const button = (
    <Button onClick={() => setCreating(true)}>
      <FolderPlus /> New Folder
    </Button>
  );
  return (
    <>
      {error && (
        <ErrorNote
          error={error}
          className="mb-4"
          action={<Button size="sm" onClick={() => void load()}>Try again</Button>}
        />
      )}
      {folders?.length === 0 && (
        <EmptyState icon={FolderIcon} title="Keep related meetings together" actions={button}>
          Make a folder for a project, a client or a team.
        </EmptyState>
      )}
      {folders && folders.length > 0 && (
        <>
          <ul onKeyDown={onArrowKeys} aria-label="Folders" className="-mx-2.5 mb-4 space-y-0.5">
            {folders.map((folder) => (
              <FolderRow key={folder.id} folder={folder} onOpen={() => onOpen(folder.id)} />
            ))}
          </ul>
          {button}
        </>
      )}
      {creating && <NewFolder onClose={() => setCreating(false)} />}
    </>
  );
}

function FolderRow({ folder, onOpen }: { folder: Folder; onOpen: () => void }) {
  return (
    <li className={ROW}>
      <IconTile icon={FolderIcon} />
      <div className="min-w-0 flex-1">
        <button type="button" data-nav-item onClick={onOpen} className={ROW_BUTTON}>
          {folder.name}
        </button>
        <p className="mt-0.5 text-caption text-muted">
          {folder.meetingCount === 0 ? "Empty" : plural(folder.meetingCount, "meeting")}
        </p>
      </div>
      <FolderMenu folder={folder} />
    </li>
  );
}
