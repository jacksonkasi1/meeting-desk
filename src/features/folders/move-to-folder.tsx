import { Check, Folder as FolderIcon, FolderMinus, Plus, Search } from "lucide-react";
import { type KeyboardEvent, useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { Popover } from "@/components/ui/popover";
import { cn } from "@/lib/cn";
import { api } from "@/services/api";
import { useFolder, useFolders } from "@/stores/folders";
import { attempt } from "@/stores/toasts";
import type { Folder, Meeting } from "@/types";
import { NewFolder } from "./new-folder";

interface MoveToFolderProps {
  meeting: Meeting;
  /** The open folder, which its own rows need not name again. */
  openFolder: string | null;
  /** Keep the trigger visible without hover (e.g., inside the meeting view). */
  alwaysShow?: boolean;
}

/** Flow-style folder assignment popover with search, existing folders, and create action. */
export function MoveToFolder({ meeting: { id, title, folderId }, openFolder, alwaysShow }: MoveToFolderProps) {
  const folders = useFolders((s) => s.folders);
  const folder = useFolder(folderId);
  const [open, setOpen] = useState(false);
  const [creating, setCreating] = useState(false);
  const move = (to: string | null) => api.setMeetingFolder(id, to);
  const showAlways = Boolean(alwaysShow || (folder && folderId !== openFolder));

  return (
    <>
      <Popover
        label={`Folders for ${title}`}
        open={open}
        onOpenChange={setOpen}
        align={alwaysShow ? "start" : "end"}
        className="flex max-h-list w-64 flex-col overflow-hidden rounded-card bg-raised shadow-pop"
        trigger={
          <Button
            variant={showAlways ? "ghost" : "secondary"}
            size="sm"
            aria-label={folder ? `${title} is in ${folder.name}. Change folder` : `Add ${title} to a folder`}
            className={cn(
              "h-7 gap-1.5 text-caption transition-opacity",
              showAlways
                ? cn("relative px-2 font-normal text-muted hover:text-ink", !alwaysShow && "ml-1")
                : "w-0 overflow-hidden px-0 font-medium opacity-0 pointer-events-none group-hover:ml-1 group-hover:w-auto group-hover:px-2 group-hover:opacity-100 group-hover:pointer-events-auto group-focus-within:ml-1 group-focus-within:w-auto group-focus-within:px-2 group-focus-within:opacity-100 group-focus-within:pointer-events-auto data-[state=open]:ml-1 data-[state=open]:w-auto data-[state=open]:px-2 data-[state=open]:opacity-100 data-[state=open]:pointer-events-auto aria-expanded:ml-1 aria-expanded:w-auto aria-expanded:px-2 aria-expanded:opacity-100 aria-expanded:pointer-events-auto",
            )}
          >
            <FolderIcon className="size-3.5" />
            <span className="max-w-28 truncate">{folder ? folder.name : "Add to folder"}</span>
          </Button>
        }
      >
        <FolderPicker
          folders={folders ?? []}
          currentId={folderId}
          onSelect={(to) => {
            setOpen(false);
            void attempt(() => move(to));
          }}
          onCreate={() => {
            setOpen(false);
            setCreating(true);
          }}
        />
      </Popover>
      {creating && (
        <NewFolder onCreated={(made) => move(made.id)} onClose={() => setCreating(false)} />
      )}
    </>
  );
}

interface FolderPickerProps {
  folders: Folder[];
  currentId: string | null;
  onSelect: (folderId: string | null) => void;
  onCreate: () => void;
}

function FolderPicker({ folders, currentId, onSelect, onCreate }: FolderPickerProps) {
  const listId = useId();
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const needle = query.trim().toLowerCase();
  const shown = folders.filter((f) => f.name.toLowerCase().includes(needle));

  const move = (next: number) => {
    const clamped = Math.min(shown.length - 1, Math.max(0, next));
    setActive(clamped);
    document.getElementById(`${listId}-${clamped}`)?.scrollIntoView({ block: "nearest" });
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "ArrowDown" && shown.length > 0) {
      move(active + 1);
      event.preventDefault();
    } else if (event.key === "ArrowUp" && shown.length > 0) {
      move(active - 1);
      event.preventDefault();
    } else if (event.key === "Enter" && shown[active]) {
      onSelect(shown[active].id);
      event.preventDefault();
    }
  };

  return (
    <>
      <div className="p-2.5 pb-2">
        <div className="flex h-8 items-center gap-2 rounded-control border border-field-line bg-field px-2.5 focus-within:border-focus">
          <Search aria-hidden className="size-3.5 shrink-0 text-muted" />
          <input
            type="text"
            autoFocus
            role="combobox"
            aria-label="Search folders"
            aria-expanded
            aria-controls={listId}
            aria-activedescendant={shown.length ? `${listId}-${active}` : undefined}
            placeholder="Search folders"
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActive(0);
            }}
            onKeyDown={onKeyDown}
            className="w-full bg-transparent text-label outline-none placeholder:text-muted"
          />
        </div>
      </div>
      <div className="flex min-h-0 flex-1 flex-col border-t border-line">
        <p className="flex items-center gap-1.5 px-3 pt-2.5 pb-1 text-micro font-medium tracking-wider text-muted uppercase">
          <FolderIcon aria-hidden className="size-3" />
          Folders
        </p>
        <div id={listId} role="listbox" aria-label="Folders" className="min-h-0 flex-1 overflow-y-auto px-1.5 pb-1.5">
          {shown.map((folder, index) => {
            const assigned = folder.id === currentId;
            return (
              <button
                key={folder.id}
                id={`${listId}-${index}`}
                type="button"
                role="option"
                aria-selected={assigned}
                onPointerMove={() => setActive(index)}
                onClick={() => onSelect(folder.id)}
                className={cn(
                  "flex h-8 w-full items-center justify-between gap-2 rounded-control px-2.5 text-left text-label transition-colors",
                  index === active ? "bg-hover text-ink" : "text-ink/90 hover:bg-hover",
                )}
              >
                <span className="truncate font-medium">{folder.name}</span>
                {assigned && <Check aria-hidden className="size-3.5 shrink-0 text-accent-text" />}
              </button>
            );
          })}
          {shown.length === 0 && (
            <p className="px-2.5 py-2.5 text-label text-muted">
              {folders.length === 0 ? "No folders yet." : "No matching folders."}
            </p>
          )}
        </div>
      </div>
      <div className="border-t border-line p-1.5">
        {currentId && (
          <button
            type="button"
            onClick={() => onSelect(null)}
            className="flex h-8 w-full items-center gap-2 rounded-control px-2.5 text-left text-label text-muted transition-colors hover:bg-hover hover:text-ink"
          >
            <FolderMinus aria-hidden className="size-3.5 shrink-0" />
            Remove from folder
          </button>
        )}
        <button
          type="button"
          onClick={onCreate}
          className="flex h-8 w-full items-center gap-2 rounded-control px-2.5 text-left text-label text-muted transition-colors hover:bg-hover hover:text-ink"
        >
          <Plus aria-hidden className="size-3.5 shrink-0" />
          Create new folder
        </button>
      </div>
    </>
  );
}
