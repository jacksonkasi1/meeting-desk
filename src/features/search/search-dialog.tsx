import { FileText, Search } from "lucide-react";
import { Dialog as Radix } from "radix-ui";
import { type KeyboardEvent, type ReactNode, useId, useState } from "react";
import { Highlight } from "@/components/highlight";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { FolderGlyph } from "@/features/folders/folder-glyph";
import { useFilters } from "@/features/meetings/filters";
import { openMeeting } from "@/features/meetings/open-meeting";
import { useReturnFocus } from "@/hooks/use-return-focus";
import { cn } from "@/lib/cn";
import { findRanges, matcher } from "@/lib/find";
import { date } from "@/lib/format";
import { useFolders } from "@/stores/folders";
import { go } from "@/stores/nav";
import { ACTIONS } from "./actions";
import { type SearchAll, useSearchAll } from "./use-search-all";

interface Result {
  id: string;
  group: string;
  icon: ReactNode;
  label: string;
  detail?: string;
  aside?: string;
  run: () => void;
}

/** Finds meetings, folders and actions from anywhere, with the keyboard alone if wanted. */
export function SearchDialog({ onClose }: { onClose: () => void }) {
  const [text, setText] = useState("");
  const [active, setActive] = useState(0);
  const listId = useId();
  const returnFocus = useReturnFocus(true);
  const { results, loading, error, retry } = useResults(text);
  const at = Math.min(active, results.length - 1);
  const pattern = matcher(text);

  const choose = (result: Result | undefined) => {
    if (!result) return;
    onClose();
    result.run();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && results.length > 0) {
      const next = (at + step + results.length) % results.length;
      setActive(next);
      document.getElementById(`${listId}-${next}`)?.scrollIntoView({ block: "nearest" });
    } else if (event.key === "Enter") choose(results[at]);
    else return;
    event.preventDefault();
  };

  return (
    <Radix.Root open onOpenChange={(open) => !open && onClose()}>
      <Radix.Portal>
        <Radix.Overlay className="fixed inset-0 z-40 bg-scrim animate-fade-in" />
        <Radix.Content
          aria-describedby={undefined}
          onCloseAutoFocus={returnFocus}
          className="fixed top-dialog-top left-1/2 z-40 flex max-h-dialog-fit-height w-dialog-fit max-w-search -translate-x-1/2 flex-col overflow-hidden rounded-panel bg-raised shadow-modal animate-dialog-in"
        >
          <Radix.Title className="sr-only">Search</Radix.Title>
          <div className="flex shrink-0 items-center gap-3 border-b border-line px-4">
            <Search aria-hidden className="size-4 shrink-0 text-muted" />
            <input
              autoFocus
              type="text"
              role="combobox"
              aria-label="Search meetings, folders and actions"
              aria-expanded
              aria-controls={listId}
              aria-activedescendant={results[at] ? `${listId}-${at}` : undefined}
              placeholder="Search meetings, folders and actions"
              value={text}
              onChange={(event) => {
                setText(event.target.value);
                setActive(0);
              }}
              onKeyDown={onKeyDown}
              className="h-12 min-w-0 flex-1 bg-transparent text-body outline-none placeholder:text-muted"
            />
          </div>
          {error && (
            <ErrorNote
              error={error}
              className="mx-2 mt-2 shrink-0"
              action={<Button size="sm" onClick={retry}>Try again</Button>}
            />
          )}
          <div id={listId} role="listbox" aria-label="Results" className="max-h-results min-h-0 overflow-y-auto p-2 empty:hidden">
            {results.map((result, index) => (
              <div key={result.id}>
                {results[index - 1]?.group !== result.group && (
                  <p aria-hidden className="px-2.5 pt-2 pb-1 text-caption text-muted">{result.group}</p>
                )}
                <button
                  type="button"
                  role="option"
                  id={`${listId}-${index}`}
                  tabIndex={-1}
                  aria-selected={index === at}
                  onPointerMove={() => setActive(index)}
                  onClick={() => choose(result)}
                  className={cn(
                    "flex w-full items-center gap-3 rounded-card px-2.5 py-2 text-left [&_svg]:size-4 [&_svg]:shrink-0 [&_svg]:stroke-[1.75]",
                    index === at && "bg-hover",
                  )}
                >
                  {result.icon}
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-label font-medium">
                      <Highlight text={result.label} ranges={findRanges(result.label, pattern)} />
                    </span>
                    {result.detail && (
                      <span className="block truncate text-caption text-muted">
                        <Highlight text={result.detail} ranges={findRanges(result.detail, pattern)} />
                      </span>
                    )}
                  </span>
                  {result.aside && <span className="shrink-0 text-caption text-muted">{result.aside}</span>}
                </button>
              </div>
            ))}
          </div>
          {results.length === 0 && !loading && !error && (
            <p role="status" className="px-6 py-8 text-center text-label text-muted">Nothing found. Try another word.</p>
          )}
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}

interface Results extends Pick<SearchAll, "error" | "retry"> {
  results: Result[];
  loading: boolean;
}

function useResults(text: string): Results {
  const { found: meetings, error, retry } = useSearchAll(text);
  const folders = useFolders((s) => s.folders) ?? [];
  const wanted = text.trim().toLowerCase();
  const named = (name: string) => name.toLowerCase().includes(wanted);
  const results: Result[] = [
    ...(meetings ?? []).map(({ meeting, matchExcerpt }) => ({
      id: meeting.id,
      group: wanted ? "Meetings" : "Recent meetings",
      icon: <FileText aria-hidden className="text-muted" />,
      label: meeting.title,
      detail: matchExcerpt ?? undefined,
      aside: date(meeting.createdAtMs),
      run: () => openMeeting(meeting, matchExcerpt ? text.trim() : undefined),
    })),
    ...folders.filter(({ name }) => wanted && named(name)).map((folder) => ({
      id: folder.id,
      group: "Folders",
      icon: <FolderGlyph folder={folder} />,
      label: folder.name,
      run: () => {
        useFilters.getState().show(folder.id);
        go({ name: "meetings" });
      },
    })),
    ...ACTIONS.filter(({ label }) => named(label)).map(({ id, label, icon, shortcut, run }) => ({
      id,
      group: "Actions",
      icon: <span aria-hidden className="flex text-muted">{icon}</span>,
      label,
      aside: shortcut,
      run,
    })),
  ];
  return { results, loading: meetings === null, error, retry };
}
