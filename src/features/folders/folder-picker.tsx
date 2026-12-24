import { Check, FolderMinus, FolderPlus, Search } from "lucide-react";
import { type KeyboardEvent, useId, useState } from "react";
import { MENU_ITEM } from "@/components/ui/menu-styles";
import { cn } from "@/lib/cn";
import type { Folder } from "@/types";
import { FolderGlyph } from "./folder-glyph";

interface FolderPickerProps {
  folders: Folder[];
  currentId: string | null;
  /** Null takes the meeting out of its folder. */
  onSelect: (folderId: string | null) => void;
  onCreate: () => void;
}

const ITEM = cn(MENU_ITEM, "w-full text-left transition-colors hover:bg-hover");

/** The folders to choose from, with a filter and a way to make another. */
export function FolderPicker({ folders, currentId, onSelect, onCreate }: FolderPickerProps) {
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
    if (event.key === "ArrowDown" && shown.length > 0) move(active + 1);
    else if (event.key === "ArrowUp" && shown.length > 0) move(active - 1);
    else if (event.key === "Enter" && shown[active]) onSelect(shown[active].id);
    else return;
    event.preventDefault();
  };

  return (
    <>
      <div className="flex shrink-0 items-center gap-2 border-b border-line px-3.5">
        <Search aria-hidden className="size-4 shrink-0 text-muted" />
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
          className="h-9 w-full bg-transparent text-label outline-none placeholder:text-muted"
        />
      </div>
      <div id={listId} role="listbox" aria-label="Folders" className="min-h-0 flex-1 overflow-y-auto p-1 empty:hidden">
        {shown.map((folder, index) => (
          <button
            key={folder.id}
            id={`${listId}-${index}`}
            type="button"
            role="option"
            aria-selected={folder.id === currentId}
            onPointerMove={() => setActive(index)}
            onClick={() => onSelect(folder.id)}
            className={cn(ITEM, "justify-between", index === active && "bg-hover")}
          >
            <FolderGlyph folder={folder} />
            <span className="min-w-0 flex-1 truncate">{folder.name}</span>
            {folder.id === currentId && <Check aria-hidden className="text-accent-text" />}
          </button>
        ))}
      </div>
      {shown.length === 0 && (
        <p className="px-3.5 py-2.5 text-label text-muted">
          {folders.length === 0 ? "No folders yet" : "No folder with that name"}
        </p>
      )}
      <div className="shrink-0 border-t border-line p-1">
        {currentId && (
          <button type="button" onClick={() => onSelect(null)} className={cn(ITEM, "text-muted hover:text-ink")}>
            <FolderMinus aria-hidden /> Remove from folder
          </button>
        )}
        <button type="button" onClick={onCreate} className={cn(ITEM, "text-muted hover:text-ink")}>
          <FolderPlus aria-hidden /> Create new folder
        </button>
      </div>
    </>
  );
}
