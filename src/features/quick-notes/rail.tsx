import { PanelLeft, PanelLeftClose, Plus, Search } from "lucide-react";
import type { RefObject } from "react";
import { AppIcon } from "@/components/app-icon";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import type { MenuGroups } from "@/components/ui/menu-items";
import { newNote, useQuickNotes } from "@/stores/quick-notes";
import type { QuickNoteInfo } from "@/types";
import { NoteList } from "./note-list";
import { TextSize } from "./text-size";
import type { QuickList } from "./use-quick-list";

interface RailProps {
  list: QuickList;
  search: RefObject<HTMLInputElement | null>;
  menuFor: (note: QuickNoteInfo) => MenuGroups;
}

/** The left edge: a few buttons, or the list of all notes. */
export function Rail({ list, search, menuFor }: RailProps) {
  const open = useQuickNotes((s) => s.desk?.listOpen ?? false);
  if (open) {
    return (
      <aside aria-label="All notes" className="flex w-44 shrink-0 flex-col px-2 pb-2 animate-fade-in @xl:w-sidebar">
        <div data-tauri-drag-region className="flex h-topbar shrink-0 items-center justify-between">
          <AppIcon className="pointer-events-none ml-1 size-5 shrink-0" />
          <IconButton label="Hide notes" shortcut="⌘E" onClick={list.toggle} className="size-titlebar">
            <PanelLeftClose />
          </IconButton>
        </div>
        <Button onClick={() => void newNote()} className="mb-2 w-full">
          <Plus /> New note
        </Button>
        <NoteList search={search} menuFor={menuFor} />
        <div className="pt-1">
          <TextSize />
        </div>
      </aside>
    );
  }
  return (
    <aside aria-label="Quick Notes" data-tauri-drag-region className="flex w-12 shrink-0 flex-col items-center gap-1 pb-2">
      <div className="pointer-events-none flex h-topbar shrink-0 items-center">
        <AppIcon className="size-5" />
      </div>
      <IconButton label="Show all notes" shortcut="⌘E" side="right" onClick={list.toggle}>
        <PanelLeft />
      </IconButton>
      <IconButton label="New note" shortcut="⌘N" side="right" onClick={() => void newNote()}>
        <Plus />
      </IconButton>
      <IconButton label="Search notes" shortcut="⌘F" side="right" onClick={list.search}>
        <Search />
      </IconButton>
      <div data-tauri-drag-region className="flex-1" />
      <TextSize />
    </aside>
  );
}
