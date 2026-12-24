import { ArrowRight, Folder } from "lucide-react";
import { useId } from "react";
import { Badge } from "@/components/ui/badge";
import { Checkbox } from "@/components/ui/checkbox";
import type { LibraryChange } from "@/types";

interface ChangeRowProps {
  change: LibraryChange;
  /** The folder does not exist yet. */
  newFolder: boolean;
  wanted: boolean;
  onChange: (wanted: boolean) => void;
}

/** One meeting, with what it is called and where it is, now and afterwards. */
export function ChangeRow({ change, newFolder, wanted, onChange }: ChangeRowProps) {
  const id = useId();
  const { currentTitle, newTitle, currentFolder, newFolder: folder } = change;
  return (
    <li className="flex items-start gap-3 py-3">
      <span className="flex h-5 items-center">
        <Checkbox id={id} checked={wanted} onChange={onChange} />
      </span>
      <label htmlFor={id} className="min-w-0 flex-1 break-words">
        {newTitle ? (
          <>
            <span className="text-muted">{currentTitle}</span>
            <Becomes />
            <span className="font-medium">{newTitle}</span>
          </>
        ) : (
          <span className="font-medium">{currentTitle}</span>
        )}
        {folder && (
          <span className="mt-1 flex flex-wrap items-center gap-x-1.5 gap-y-1 text-label text-muted">
            <Folder aria-hidden className="size-3.5 shrink-0" />
            {currentFolder ? (
              <span>
                {currentFolder}
                <Becomes />
                <span className="text-ink">{folder}</span>
              </span>
            ) : (
              <span className="text-ink">
                <span className="sr-only">In folder </span>
                {folder}
              </span>
            )}
            {newFolder && <Badge tone="accent">New folder</Badge>}
          </span>
        )}
      </label>
    </li>
  );
}

function Becomes() {
  return (
    <>
      {" "}
      <span className="sr-only">becomes</span>
      <ArrowRight aria-hidden className="mx-1 inline size-3.5 align-middle text-muted" />{" "}
    </>
  );
}
