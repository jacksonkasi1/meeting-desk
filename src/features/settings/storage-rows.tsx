import { Button } from "@/components/ui/button";
import { Row } from "@/components/ui/rows";
import { bytes } from "@/lib/format";
import { useSettings } from "@/stores/settings";
import { useStorageFolder } from "./use-storage-folder";

/** Where recordings are kept and how much space there is. */
export function StorageRows({ savedPath }: { savedPath: string | null }) {
  const info = useSettings((s) => s.info);
  const { choosing, choose } = useStorageFolder();
  return (
    <>
      <Row
        title="Recordings folder"
        description={
          <>
            <p data-selectable>{info?.storagePath ?? savedPath}</p>
            <p>If you change it, existing recordings stay where they are.</p>
          </>
        }
      >
        <Button size="sm" disabled={choosing} onClick={() => void choose()}>
          Choose Folder…
        </Button>
      </Row>
      {info && (
        <Row title="Space">
          <span className="text-muted tabular-nums">
            {bytes(info.audioBytes + info.databaseBytes)} used, {bytes(info.freeBytes)} free
          </span>
        </Row>
      )}
    </>
  );
}
