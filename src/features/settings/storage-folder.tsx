import { Button } from "@/components/ui/button";
import { Note } from "@/components/ui/note";
import { Row } from "@/components/ui/rows";
import { useSettings } from "@/stores/settings";
import { useStorageFolder } from "./use-storage-folder";

/** Where recordings are kept. */
export function StorageFolder({ savedPath }: { savedPath: string | null }) {
  const path = useSettings((s) => s.info?.storagePath);
  const { choosing, choose } = useStorageFolder();
  return (
    <Row
      title="Recordings folder"
      description={
        <>
          <p data-selectable>{path ?? savedPath}</p>
          <p>If you change it, existing recordings stay where they are.</p>
        </>
      }
    >
      <Button size="sm" disabled={choosing} onClick={() => void choose()}>
        Choose Folder…
      </Button>
    </Row>
  );
}

export function FolderMissing() {
  const missing = useSettings((s) => s.info?.storageAvailable === false);
  if (!missing) return null;
  return (
    <Note tone="warn" role="alert" className="mb-7">
      The recordings folder isn't available. Reconnect the disk or choose another folder below. You
      can't record until then.
    </Note>
  );
}
