import { Ellipsis, Folder as FolderIcon } from "lucide-react";
import { type KeyboardEvent, useState } from "react";
import { IconTile } from "@/components/icon-tile";
import { InlineName } from "@/components/inline-name";
import { ActionMenu } from "@/components/ui/action-menu";
import { ContextMenu } from "@/components/ui/context-menu";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/cn";
import { plural } from "@/lib/format";
import { ROW, ROW_ACTION, ROW_BUTTON } from "@/lib/row-styles";
import { api } from "@/services/api";
import type { Folder } from "@/types";
import { folderActions } from "./folder-actions";
import { DeleteFolder, type FolderQuestion } from "./folder-dialogs";

export function FolderRow({ folder, onOpen }: { folder: Folder; onOpen: () => void }) {
  const { id, name, meetingCount } = folder;
  const [asking, setAsking] = useState<FolderQuestion | null>(null);
  const close = () => setAsking(null);
  const groups = () => folderActions(setAsking, onOpen);
  const onKeyDown = (event: KeyboardEvent) => {
    if (!(event.target as HTMLElement).matches("[data-nav-item]")) return;
    if (event.key === "F2") setAsking("rename");
    else if (event.key === "Backspace" || event.key === "Delete") setAsking("delete");
    else return;
    event.preventDefault();
  };
  const groupsFor = (target: HTMLElement) => {
    target.closest("li")?.querySelector<HTMLElement>("[data-nav-item]")?.focus({ preventScroll: true });
    return groups();
  };
  return (
    <li onKeyDown={onKeyDown}>
      <ContextMenu label={`Folder ${name}`} groupsFor={groupsFor} className={ROW}>
        <IconTile icon={FolderIcon} />
        <div className="min-w-0 flex-1">
          {asking === "rename" ? (
            <InlineName
              label="Folder name"
              value={name}
              onSave={(next) => api.renameFolder(id, next)}
              onClose={close}
            />
          ) : (
            <button type="button" data-nav-item onClick={onOpen} className={ROW_BUTTON}>
              {name}
            </button>
          )}
          <p className="text-caption text-muted">{meetingCount === 0 ? "Empty" : plural(meetingCount, "meeting")}</p>
        </div>
        <ActionMenu
          groups={groups}
          trigger={
            <Button variant="ghost" aria-label={`More actions for folder ${name}`} className={cn(ROW_ACTION, "px-0")}>
              <Ellipsis />
            </Button>
          }
        />
      </ContextMenu>
      {asking === "delete" && <DeleteFolder folder={folder} onClose={close} />}
    </li>
  );
}
