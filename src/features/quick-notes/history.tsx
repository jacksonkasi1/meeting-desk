import { useState } from "react";
import { type EarlierText, VersionsButton } from "@/features/notes/tools/versions-button";
import { dateTime } from "@/lib/format";
import { quickNotes } from "@/services/quick-notes";
import { restoreQuickVersion } from "@/stores/quick-text";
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
        about: dateTime(savedAtMs),
      })),
    );
  };
  return (
    <VersionsButton
      label="Earlier versions"
      versions={versions}
      none="There are none yet. They are kept while you write."
      onOpen={() => void load()}
      onRestore={(version) => restoreQuickVersion(id, version)}
    />
  );
}
