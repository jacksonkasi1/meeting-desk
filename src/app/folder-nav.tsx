import { Plus } from "lucide-react";
import { type KeyboardEvent, useState } from "react";
import { InlineName } from "@/components/inline-name";
import { ContextMenu } from "@/components/ui/context-menu";
import { useRail } from "@/features/assistant/use-panel-space";
import { folderActions } from "@/features/folders/folder-actions";
import { FolderDialogs, type FolderQuestion } from "@/features/folders/folder-dialogs";
import { FolderGlyph } from "@/features/folders/folder-glyph";
import { NewFolder } from "@/features/folders/new-folder";
import { useFilters } from "@/features/meetings/filters";
import { api } from "@/services/api";
import { useFolders } from "@/stores/folders";
import { go, useNav } from "@/stores/nav";
import type { Folder } from "@/types";
import { NavItem } from "./nav-item";

function openFolder(id: string | null): void {
  useFilters.getState().show(id);
  go({ name: "meetings" });
}

/** The folders of a person, one click from everywhere. */
export function FolderNav() {
  const folders = useFolders((s) => s.folders);
  const [creating, setCreating] = useState(false);
  const collapsed = useRail();
  return (
    <section aria-label="Folders" className="flex flex-col gap-0.5 pt-5">
      {!collapsed && <h2 className="px-2.5 pb-1 text-caption text-muted">Your workspace</h2>}
      <ul className="flex flex-col gap-0.5 empty:hidden">
        {folders?.map((folder) => <FolderItem key={folder.id} folder={folder} />)}
      </ul>
      <NavItem dense icon={<Plus aria-hidden className="text-muted" />} label="New Folder" onClick={() => setCreating(true)} />
      {creating && <NewFolder onClose={() => setCreating(false)} />}
    </section>
  );
}

function FolderItem({ folder }: { folder: Folder }) {
  const { id, name, meetingCount } = folder;
  const [asking, setAsking] = useState<FolderQuestion | null>(null);
  const current = useNav((s) => s.route.name === "meetings");
  const chosen = useFilters((s) => s.folderId === id);
  const close = () => setAsking(null);
  const onKeyDown = (event: KeyboardEvent) => {
    if (!(event.target as HTMLElement).matches("[data-nav-item]")) return;
    if (event.key === "F2") setAsking("rename");
    else if (event.key === "Backspace" || event.key === "Delete") setAsking("delete");
    else return;
    event.preventDefault();
  };
  const groupsFor = (target: HTMLElement) => {
    // The keyboard comes back here when the menu closes.
    target.closest<HTMLElement>("[data-nav-item]")?.focus({ preventScroll: true });
    return folderActions(setAsking, () => openFolder(id));
  };
  return (
    <li onKeyDown={onKeyDown}>
      <ContextMenu label={`Folder ${name}`} groupsFor={groupsFor}>
        {asking === "rename" ? (
          <div className="flex h-7.5 items-center gap-2.5 px-2.5">
            <FolderGlyph folder={folder} />
            <InlineName
              label="Folder name"
              value={name}
              onSave={(next) => api.renameFolder(id, next)}
              onClose={close}
              className="text-label"
            />
          </div>
        ) : (
          <NavItem
            dense
            icon={<FolderGlyph folder={folder} />}
            label={name}
            current={current && chosen}
            aside={<span aria-hidden className="text-micro text-muted tabular-nums">{meetingCount}</span>}
            onClick={() => openFolder(id)}
          />
        )}
      </ContextMenu>
      <FolderDialogs asking={asking} folder={folder} onDeleted={() => chosen && useFilters.getState().show(null)} onClose={close} />
    </li>
  );
}
