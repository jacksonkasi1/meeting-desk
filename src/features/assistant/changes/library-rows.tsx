import { Folder } from "lucide-react";
import { useId, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { useFolders } from "@/stores/folders";
import type { LibraryChange } from "@/types";
import { Becomes } from "./becomes";
import { isNewFolder } from "./new-folder";

/** More than this pushes the buttons out of sight. */
const SHOWN = 6;

interface LibraryRowsProps {
  changes: LibraryChange[];
  /** Positions of the changes a person does not want. */
  skipped: ReadonlySet<number>;
  onSkip?: (skipped: ReadonlySet<number>) => void;
}

/** New titles and folders, each to be ticked or not. */
export function LibraryRows({ changes, skipped, onSkip }: LibraryRowsProps) {
  const id = useId();
  const [all, setAll] = useState(false);
  const toggle = (index: number, wanted: boolean) => {
    const next = new Set(skipped);
    if (wanted) next.delete(index);
    else next.add(index);
    onSkip?.(next);
  };
  const shown = all || changes.length <= SHOWN + 1 ? changes : changes.slice(0, SHOWN);
  return (
    <div>
      {onSkip && changes.length > 1 && (
        <div className="mb-2 flex items-center gap-2.5 text-muted">
          <Checkbox
            id={id}
            checked={skipped.size === 0}
            onChange={(on) => onSkip(new Set(on ? [] : changes.keys()))}
          />
          <label htmlFor={id}>
            {skipped.size === 0 ? "All" : `${changes.length - skipped.size} of ${changes.length}`}
          </label>
        </div>
      )}
      <ul className="space-y-2">
        {shown.map((change, index) => (
          <Row
            key={`${change.meetingId}-${index}`}
            change={change}
            wanted={!skipped.has(index)}
            onChange={onSkip && ((wanted) => toggle(index, wanted))}
          />
        ))}
      </ul>
      {shown.length < changes.length && (
        <Button variant="link" className="mt-2 text-label" onClick={() => setAll(true)}>
          Show all {changes.length}
        </Button>
      )}
    </div>
  );
}

interface RowProps {
  change: LibraryChange;
  wanted: boolean;
  onChange?: (wanted: boolean) => void;
}

function Row({ change, wanted, onChange }: RowProps) {
  const id = useId();
  const folders = useFolders((s) => s.folders) ?? [];
  const { currentTitle, newTitle, currentFolder, newFolder } = change;
  if (!onChange && !wanted) return null;
  return (
    <li className="flex items-start gap-2.5">
      {onChange && <Checkbox id={id} checked={wanted} onChange={onChange} />}
      <label htmlFor={onChange && id} className="min-w-0 flex-1 break-words">
        {newTitle ? <Becomes before={currentTitle} after={newTitle} /> : currentTitle}
        {newFolder && (
          <span className="mt-0.5 flex flex-wrap items-center gap-x-1.5 gap-y-1 text-caption text-muted">
            <Folder aria-hidden className="size-3.5 shrink-0" />
            <span className="sr-only">In folder </span>
            {currentFolder ? <Becomes before={currentFolder} after={newFolder} /> : newFolder}
            {onChange && isNewFolder(newFolder, folders) && <Badge tone="accent">New folder</Badge>}
          </span>
        )}
      </label>
    </li>
  );
}
