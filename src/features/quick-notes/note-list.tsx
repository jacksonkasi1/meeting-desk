import { type KeyboardEvent, type RefObject, useCallback, useState } from "react";
import { flushSync } from "react-dom";
import { Button } from "@/components/ui/button";
import { ContextMenu } from "@/components/ui/context-menu";
import type { MenuGroups } from "@/components/ui/menu-items";
import { ErrorNote } from "@/components/ui/note";
import { SearchInput } from "@/components/ui/search-input";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { useDebounced } from "@/hooks/use-debounced";
import { useResource } from "@/hooks/use-resource";
import { useSteps } from "@/hooks/use-steps";
import { quickNotes } from "@/services/quick-notes";
import { useQuickNotes } from "@/stores/quick-notes";
import type { QuickNoteInfo } from "@/types";
import { NoteRow } from "./note-row";

const SEARCH_MS = 150;

interface NoteListProps {
  search: RefObject<HTMLInputElement | null>;
  menuFor: (note: QuickNoteInfo) => MenuGroups;
}

/** All quick notes, last changed first, and a search in their words. */
export function NoteList({ search, menuFor }: NoteListProps) {
  const [query, setQuery] = useState("");
  const settled = useDebounced(query.trim(), SEARCH_MS);
  const load = useCallback(() => quickNotes.list(settled || null), [settled]);
  const { data: notes, error, reload } = useResource(load, "quick-notes-changed");
  const current = useQuickNotes((s) => s.desk?.current);
  const { count, more, end, all } = useSteps(notes?.length ?? 0);
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    // End goes to the last note there is, not to the last one drawn.
    if (event.key === "End" && more) flushSync(all);
    onArrowKeys(event);
  };
  return (
    <>
      <SearchInput
        ref={search}
        label="Search notes"
        placeholder="Search"
        value={query}
        onChange={setQuery}
        onKeyDown={(event) => {
          if (event.key !== "Escape" || !query) return;
          event.stopPropagation();
          setQuery("");
        }}
      />
      <div onKeyDown={onKeyDown} className="-mx-1 mt-2 min-h-0 flex-1 overflow-y-auto p-1">
        {error && <ErrorNote error={error} action={<Button size="sm" onClick={reload}>Try again</Button>} />}
        {notes?.length === 0 && (
          <p role="status" className="px-2 py-1 text-label text-muted">
            {settled ? "No match" : "No notes yet"}
          </p>
        )}
        <ContextMenu
          label="Note"
          groupsFor={(clicked) => {
            const id = clicked.closest<HTMLElement>("li[data-note]")?.dataset.note;
            const note = notes?.find((other) => other.id === id);
            return note ? menuFor(note) : null;
          }}
        >
          <ul aria-label="Notes" className="space-y-0.5">
            {notes?.slice(0, count).map((note) => (
              <NoteRow key={note.id} note={note} query={settled} current={note.id === current} menu={() => menuFor(note)} />
            ))}
          </ul>
        </ContextMenu>
        {more && <div ref={end} aria-hidden />}
      </div>
    </>
  );
}
