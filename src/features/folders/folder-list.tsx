import { Folder as FolderIcon, FolderPlus } from "lucide-react";
import { useState } from "react";
import { EmptyState } from "@/components/empty-state";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { useFolders } from "@/stores/folders";
import { FolderRow } from "./folder-row";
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
          <ul onKeyDown={onArrowKeys} aria-label="Folders" className="-mx-2.5 mb-3 space-y-0.5">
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
