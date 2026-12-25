import { FolderPlus } from "lucide-react";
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
import { cn } from "@/lib/cn";
import { useFolded } from "@/stores/folded";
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
  const { folded, toggle } = useFolded();
  // Icons alone have no heading to unfold them with, so they all show.
  const hidden = folded && !collapsed;
  return (
    <section aria-label="Folders" className="flex flex-col gap-0.5 pt-4">
      {!collapsed && (
        <h2>
          <button
            type="button"
            data-nav-item
            aria-expanded={!folded}
            onClick={toggle}
            className="flex h-7 items-center gap-1.5 rounded-control px-2.5 text-caption font-medium text-muted transition-colors hover:text-ink"
          >
            Folders
            <Triangle folded={folded} />
          </button>
        </h2>
      )}
      {!hidden && (
        <ul className="flex flex-col gap-0.5 empty:hidden">
          {folders?.map((folder) => <FolderItem key={folder.id} folder={folder} />)}
        </ul>
      )}
      <NavItem
        dense
        icon={<FolderPlus aria-hidden strokeWidth={1.75} className="text-muted" />}
        label="New Folder"
        onClick={() => setCreating(true)}
      />
      {creating && <NewFolder onClose={() => setCreating(false)} />}
    </section>
  );
}

/** Points down while the folders show, and to the side while they are folded away. */
function Triangle({ folded }: { folded: boolean }) {
  return (
    <svg aria-hidden viewBox="0 0 8 8" className={cn("size-2 fill-current transition-transform", folded && "-rotate-90")}>
      <path d="M0.8 2h6.4L4 6.6z" />
    </svg>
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
