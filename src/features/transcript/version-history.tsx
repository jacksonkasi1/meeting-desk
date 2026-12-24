import { RotateCcw, X } from "lucide-react";
import { Dialog as Radix } from "radix-ui";
import { useEffect, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { useReturnFocus } from "@/hooks/use-return-focus";
import { api } from "@/services/api";
import { notifyDone } from "@/stores/brief";
import { attempt } from "@/stores/toasts";
import type { Transcript, TranscriptVersion, TranscriptVersionInfo } from "@/types";
import { compareVersions } from "./compare-versions";
import { VersionList } from "./version-list";
import { VersionPreview } from "./version-preview";
import { VersionSummary } from "./version-summary";

interface VersionHistoryProps {
  transcript: Transcript;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onRestored: (transcript: Transcript) => void;
}

/** Google Docs-style version timeline with preview, change highlighting, and restore. */
export function VersionHistory({ transcript, open, onOpenChange, onRestored }: VersionHistoryProps) {
  const { meeting } = transcript;
  const returnFocus = useReturnFocus(open);
  const [loadedList, setLoadedList] = useState<{ meetingId: string; items: TranscriptVersionInfo[] } | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [loadedPair, setLoadedPair] = useState<{
    key: string;
    preview: TranscriptVersion | null;
    compare: TranscriptVersion | null;
  } | null>(null);
  const [showChanges, setShowChanges] = useState(true);
  const [restoring, setRestoring] = useState(false);

  useEffect(() => {
    if (!open) return;
    let active = true;
    void attempt(() => api.listTranscriptVersions(meeting.id)).then((items) => {
      if (!active || !items) return;
      setLoadedList({ meetingId: meeting.id, items });
          });
    return () => {
      active = false;
    };
  }, [open, meeting.id, transcript]);

  const versions = loadedList?.meetingId === meeting.id ? loadedList.items : null;
  const activeId = selectedId && versions?.some((v) => v.id === selectedId) ? selectedId : versions?.[0]?.id ?? null;
  const selectedIndex = versions && activeId ? versions.findIndex((v) => v.id === activeId) : -1;
  const selectedInfo = selectedIndex >= 0 && versions ? versions[selectedIndex] : null;
  const isCurrent = selectedIndex === 0;
  // Older versions compare to their predecessor; the original compares to the latest version.
  const compareInfo =
    versions && selectedIndex >= 0
      ? versions[selectedIndex + 1] ?? (versions.length > 1 ? versions[0] : null)
      : null;
  const compareId = compareInfo && compareInfo.id !== activeId ? compareInfo.id : null;
  const pairKey = activeId ? `${meeting.id}:${activeId}:${compareId ?? ""}` : null;

  useEffect(() => {
    if (!open || !activeId || !pairKey) return;
    let active = true;
    void Promise.all([
      attempt(() => api.getTranscriptVersion(meeting.id, activeId)),
      compareId ? attempt(() => api.getTranscriptVersion(meeting.id, compareId)) : Promise.resolve(null),
    ]).then(([target, base]) => {
      if (!active) return;
      setLoadedPair({ key: pairKey, preview: target ?? null, compare: base ?? null });
    });
    return () => {
      active = false;
    };
  }, [open, meeting.id, activeId, compareId, pairKey]);

  const preview = pairKey && loadedPair?.key === pairKey ? loadedPair.preview : null;
  const compare = pairKey && loadedPair?.key === pairKey ? loadedPair.compare : null;

  // Only the original has nothing before it, so it is compared with the newest.
  const otherIs = versions && selectedIndex === versions.length - 1 ? "after" : "before";
  const compared = useMemo(
    () =>
      showChanges && preview && compare
        ? compareVersions(preview, compare, otherIs === "before" ? "after" : "before")
        : null,
    [showChanges, preview, compare, otherIs],
  );

  const restore = async () => {
    if (!selectedInfo || isCurrent) return;
    setRestoring(true);
    const updated = await attempt(() => api.restoreTranscriptVersion(meeting.id, selectedInfo.id));
    setRestoring(false);
    if (!updated) return;
    onRestored(updated);
    notifyDone("Version restored");
    onOpenChange(false);
  };

  return (
    <Radix.Root open={open} onOpenChange={onOpenChange}>
      <Radix.Portal>
        <Radix.Overlay className="fixed inset-0 z-40 bg-scrim animate-fade-in" />
        <Radix.Content
          onCloseAutoFocus={returnFocus}
          aria-describedby={undefined}
          className="fixed inset-y-0 right-0 z-40 flex w-history max-w-full flex-col bg-raised shadow-modal animate-sheet-in"
        >
          <header className="flex shrink-0 items-center justify-between gap-4 border-b border-line px-6 py-4">
            <div className="min-w-0">
              <Radix.Title className="text-heading font-semibold">Version history</Radix.Title>
              <p className="mt-0.5 truncate text-caption text-muted">{meeting.title}</p>
            </div>
            <Radix.Close asChild>
              <Button variant="ghost" aria-label="Close" className="size-8 shrink-0 px-0">
                <X />
              </Button>
            </Radix.Close>
          </header>

          <div className="flex min-h-0 flex-1">
            <aside
              aria-label="Versions"
              className="w-60 shrink-0 overflow-y-auto border-r border-line bg-preview p-3"
            >
              <VersionList versions={versions} activeId={activeId} onSelect={setSelectedId} />
            </aside>

            <section aria-label="Version preview" className="flex min-w-0 flex-1 flex-col">
              <div className="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-line px-5 py-3">
                <label className="flex cursor-pointer items-center gap-2.5 text-label font-medium text-ink">
                  <Switch
                    label="Show changes"
                    checked={showChanges}
                    onChange={setShowChanges}
                  />
                  <span>Show changes</span>
                </label>
                {selectedInfo && !isCurrent && (
                  <Button
                    size="sm"
                    variant="primary"
                    disabled={restoring || !preview}
                    onClick={() => void restore()}
                  >
                    <RotateCcw className="size-3.5" />
                    {restoring ? "Restoring…" : "Restore this version"}
                  </Button>
                )}
              </div>

              {selectedInfo && (
                <VersionSummary
                  version={selectedInfo}
                  other={showChanges ? (compareInfo ?? null) : null}
                  otherIs={otherIs}
                  changes={compared ? compared.filter((p) => p.changed).length : null}
                />
              )}

              <div className="min-h-0 flex-1 overflow-y-auto px-6 py-4">
                {!preview ? (
                  <p className="text-label text-muted animate-late-in">
                    {versions?.length === 0 ? "Make an edit to create your first version." : "Loading preview…"}
                  </p>
                ) : (
                  <VersionPreview version={preview} compared={compared} otherIs={otherIs} />
                )}
              </div>
            </section>
          </div>
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}
