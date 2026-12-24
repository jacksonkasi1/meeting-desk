import { useState } from "react";
import { VersionsButton } from "@/features/notes/tools/versions-button";
import type { EarlierText } from "@/features/notes/tools/versions-panel";
import { dateTime } from "@/lib/format";
import { quickNotes } from "@/services/quick-notes";
import { restoreQuickVersion } from "@/stores/quick-text";
import { quickKey } from "@/stores/texts";
import { attempt } from "@/stores/toasts";

/** Earlier states of a quick note, asked for when a person looks for them. */
export function QuickHistory({ id }: { id: string }) {
  const [versions, setVersions] = useState<EarlierText[] | null>(null);
  const load = async () => {
    const found = await attempt(() => quickNotes.versions(id));
    setVersions(
      (found ?? []).map(({ version, savedAtMs, excerpt }) => ({
        id: version,
        opening: excerpt,
        date: dateTime(savedAtMs),
      })),
    );
  };
  return (
    <VersionsButton
      textKey={quickKey(id)}
      label="Earlier versions"
      versions={versions}
      none="There are none yet. They are kept while you write."
      onOpen={() => void load()}
      onRead={(version) => quickNotes.version(id, version)}
      onRestore={async (version) => {
        await restoreQuickVersion(id, version);
        // What was there until now is one of them.
        await load();
      }}
    />
  );
}
