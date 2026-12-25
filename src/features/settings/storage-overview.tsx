import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { bytes } from "@/lib/format";
import { useSettings } from "@/stores/settings";
import type { StorageKind, StorageReport } from "@/types";
import { StorageBar } from "./storage-bar";
import { StorageClean } from "./storage-clean";
import { canClean, storageShares } from "./storage-kinds";
import { StorageRow } from "./storage-row";

const BUTTONS: Record<StorageKind, { text: string; label: string }> = {
  audio: { text: "Delete…", label: "Delete recordings…" },
  meetings: { text: "Move to Trash…", label: "Move to Trash: all meetings…" },
  index: { text: "Delete…", label: "Delete search index…" },
  trash: { text: "Empty…", label: "Empty Trash…" },
};

interface StorageOverviewProps {
  report: StorageReport;
  onClean: (kind: StorageKind) => Promise<void>;
}

/** The total, how it is shared, and a way to clean each kind. */
export function StorageOverview({ report, onClean }: StorageOverviewProps) {
  const [asking, setAsking] = useState<{ kind: StorageKind; report: StorageReport } | null>(null);
  const elsewhere = useSettings((s) => s.info?.storagePath.startsWith("/Volumes/") ?? false);
  const shares = storageShares(report);
  const total = shares.reduce((sum, share) => sum + share.bytes, 0);
  return (
    <section aria-label="Space" className="mb-7">
      <dl className="mb-4 flex flex-wrap gap-x-10 gap-y-3">
        <Figure name="Used by Meeting Desk" value={bytes(total)} />
        {report.diskBytes > 0 && (
          <Figure name={elsewhere ? "Free on the recordings disk" : "Free on this Mac"} value={bytes(report.freeBytes)} />
        )}
      </dl>
      <StorageBar shares={shares} />
      <Card className="@container mt-4 px-4">
        <ul aria-label="What takes space" className="divide-y divide-line">
          {shares.map((share) => {
            const kind = share.id;
            return (
              <StorageRow key={kind} name={share.name} detail={share.detail} size={share.bytes} color={share.color}>
                {kind !== "models" && (
                  <Button
                    size="sm"
                    aria-label={BUTTONS[kind].label}
                    disabled={!canClean(kind, report)}
                    onClick={() => setAsking({ kind, report })}
                  >
                    {BUTTONS[kind].text}
                  </Button>
                )}
              </StorageRow>
            );
          })}
        </ul>
      </Card>
      {asking && <StorageClean {...asking} onClean={onClean} onClose={() => setAsking(null)} />}
    </section>
  );
}

function Figure({ name, value }: { name: string; value: string }) {
  return (
    <div className="flex flex-col-reverse">
      <dt className="text-label text-muted">{name}</dt>
      <dd className="text-title font-semibold tracking-tight tabular-nums">{value}</dd>
    </div>
  );
}
