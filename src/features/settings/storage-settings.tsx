import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { RowGroup } from "@/components/ui/rows";
import type { PanelProps } from "./panel";
import { FolderMissing, StorageFolder } from "./storage-folder";
import { StorageModels } from "./storage-models";
import { StorageOverview } from "./storage-overview";
import { StorageSearch } from "./storage-search";
import { useStorage } from "./use-storage";

/** What Meeting Desk keeps on this Mac, and cleaning it. */
export function StorageSettings({ settings, update }: PanelProps) {
  const { report, error, reload, clean } = useStorage();
  return (
    <>
      <FolderMissing />
      {error && (
        <ErrorNote
          error={error}
          className="mb-7"
          action={<Button size="sm" onClick={reload}>Try again</Button>}
        />
      )}
      {report && (
        <>
          <StorageOverview report={report} onClean={clean} />
          <RowGroup title="Search">
            <StorageSearch
              index={report.index}
              on={settings.searchByMeaning}
              onChange={(searchByMeaning) => update({ searchByMeaning })}
            />
          </RowGroup>
          <StorageModels models={report.models} />
        </>
      )}
      <RowGroup title="Location">
        <StorageFolder savedPath={settings.storagePath} />
      </RowGroup>
    </>
  );
}
