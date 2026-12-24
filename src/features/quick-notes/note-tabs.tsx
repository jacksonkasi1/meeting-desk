import { Plus, X } from "lucide-react";
import { useEffect, useRef } from "react";
import { ContextMenu } from "@/components/ui/context-menu";
import { IconButton } from "@/components/ui/icon-button";
import type { MenuGroups } from "@/components/ui/menu-items";
import { cn } from "@/lib/cn";
import { closeNote, newNote, openNote, titleOf, useQuickNotes } from "@/stores/quick-notes";
import type { QuickNoteInfo } from "@/types";

const NEW: Omit<QuickNoteInfo, "id"> = { title: "", updatedAtMs: 0, meetingId: null, excerpt: null };

/** The open notes. A window with many of them scrolls sideways. */
export function NoteTabs({ menuFor }: { menuFor: (note: QuickNoteInfo) => MenuGroups }) {
  const desk = useQuickNotes((s) => s.desk);
  const notes = useQuickNotes((s) => s.notes);
  const { open = [], current = null } = desk ?? {};
  const shown = open.map((id) => notes?.find((note) => note.id === id) ?? { ...NEW, id });
  return (
    <div data-tauri-drag-region className="flex min-w-0 flex-1 items-center gap-1">
      <ContextMenu
        label="Note"
        className="min-w-0"
        groupsFor={(clicked) => {
          const id = clicked.closest<HTMLElement>("li[data-note]")?.dataset.note;
          const note = shown.find((other) => other.id === id);
          return note ? menuFor(note) : null;
        }}
      >
        <nav aria-label="Open notes" className="overflow-x-auto [&::-webkit-scrollbar]:hidden">
          <ul className="flex items-center gap-0.5">
            {shown.map((note) => (
              <Tab key={note.id} note={note} current={note.id === current} />
            ))}
          </ul>
        </nav>
      </ContextMenu>
      <IconButton label="New note" shortcut="⌘N" onClick={() => void newNote()} className="size-titlebar [&_svg]:size-4">
        <Plus />
      </IconButton>
    </div>
  );
}

function Tab({ note, current }: { note: QuickNoteInfo; current: boolean }) {
  const tab = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (current) tab.current?.scrollIntoView({ inline: "nearest", block: "nearest" });
  }, [current]);
  const title = titleOf(note);
  return (
    <li
      ref={tab}
      data-note={note.id}
      className={cn(
        "group flex h-titlebar max-w-36 min-w-20 items-center rounded-control pr-0.5 transition-colors",
        current ? "bg-press" : "text-muted hover:bg-hover hover:text-ink",
      )}
    >
      <button
        type="button"
        aria-current={current ? "page" : undefined}
        onClick={() => openNote(note.id)}
        className="h-full min-w-0 flex-1 truncate rounded-control pl-2.5 text-left text-label -outline-offset-2"
      >
        {title}
      </button>
      <IconButton
        label={`Close ${title}`}
        hint="Close"
        shortcut={current ? "⌘W" : undefined}
        onClick={() => void closeNote(note.id)}
        className={cn(
          "size-5 rounded-full transition-opacity [&_svg]:size-3",
          !current && "opacity-0 group-hover:opacity-100 focus-visible:opacity-100",
        )}
      >
        <X />
      </IconButton>
    </li>
  );
}
