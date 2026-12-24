import { Checkbox } from "@/components/ui/checkbox";
import { useFolders } from "@/stores/folders";
import type { LibraryChange } from "@/types";
import { ChangeRow } from "./change-row";
import { isNewFolder } from "./changes";

interface ChangeListProps {
  changes: LibraryChange[];
  /** Positions of the changes a person does not want. */
  skipped: ReadonlySet<number>;
  onSkip: (skipped: ReadonlySet<number>) => void;
}

/** Everything a request would change, each to be ticked or not. */
export function ChangeList({ changes, skipped, onSkip }: ChangeListProps) {
  const folders = useFolders((s) => s.folders) ?? [];
  const toggle = (index: number, wanted: boolean) => {
    const next = new Set(skipped);
    if (wanted) next.delete(index);
    else next.add(index);
    onSkip(next);
  };
  return (
    <div>
      {changes.length > 1 && (
        <div className="flex items-center gap-3 border-b border-line pb-3">
          <Checkbox
            id="all-changes"
            checked={skipped.size === 0}
            onChange={(all) => onSkip(new Set(all ? [] : changes.keys()))}
          />
          <label htmlFor="all-changes" className="text-label text-muted">
            All {changes.length} changes
          </label>
        </div>
      )}
      <ul aria-label="Planned changes" className="divide-y divide-line">
        {changes.map((change, index) => (
          <ChangeRow
            key={`${change.meetingId}-${index}`}
            change={change}
            newFolder={change.newFolder !== null && isNewFolder(change.newFolder, folders)}
            wanted={!skipped.has(index)}
            onChange={(wanted) => toggle(index, wanted)}
          />
        ))}
      </ul>
    </div>
  );
}
