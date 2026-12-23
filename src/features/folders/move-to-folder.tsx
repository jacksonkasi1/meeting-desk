import { Folder as FolderIcon, FolderMinus, FolderPlus } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Menu, MenuChoice, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { cn } from "@/lib/cn";
import { api } from "@/services/api";
import { useFolder, useFolders } from "@/stores/folders";
import { attempt } from "@/stores/toasts";
import type { Meeting } from "@/types";
import { NewFolder } from "./new-folder";

interface MoveToFolderProps {
  meeting: Meeting;
  /** The open folder, which its own rows need not name again. */
  openFolder: string | null;
}

/** On a row: names the meeting's folder, or offers one while pointed at. */
export function MoveToFolder({ meeting: { id, title, folderId }, openFolder }: MoveToFolderProps) {
  const folders = useFolders((s) => s.folders);
  const folder = useFolder(folderId);
  const [creating, setCreating] = useState(false);
  const move = (to: string | null) => api.setMeetingFolder(id, to);
  return (
    <>
      <Menu
        trigger={
          <Button
            variant="ghost"
            size="sm"
            aria-label={folder ? `${title} is in ${folder.name}. Change folder` : `Add ${title} to a folder`}
            className={cn(
              "gap-1.5 px-2 font-normal",
              // Takes no room until the row is pointed at, yet Tab reaches it.
              folder && folderId !== openFolder
                ? "relative"
                : "absolute opacity-0 group-focus-within:relative group-focus-within:opacity-100 group-hover:relative group-hover:opacity-100 aria-expanded:relative aria-expanded:opacity-100",
            )}
          >
            <FolderIcon />
            <span className="max-w-28 truncate">{folder ? folder.name : "Add to Folder"}</span>
          </Button>
        }
      >
        {folders && folders.length > 0 && (
          <>
            <MenuChoice
              label="Folder"
              value={folderId ?? ""}
              options={folders.map((f) => ({ value: f.id, label: f.name }))}
              onChange={(to) => void attempt(() => move(to))}
            />
            <MenuSeparator />
          </>
        )}
        <MenuItem onSelect={() => setCreating(true)}>
          <FolderPlus /> New Folder…
        </MenuItem>
        {folder && (
          <MenuItem onSelect={() => void attempt(() => move(null))}>
            <FolderMinus /> Remove from Folder
          </MenuItem>
        )}
      </Menu>
      {creating && (
        <NewFolder onCreated={(made) => move(made.id)} onClose={() => setCreating(false)} />
      )}
    </>
  );
}
