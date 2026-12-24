import { X } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef } from "react";
import { PanelHeader, PanelTool } from "@/components/panel-header";
import { SidePanel } from "@/components/side-panel";
import { usePanelMax } from "@/features/assistant/use-panel-space";
import { useDictationHere } from "@/features/dictation/here";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { useResizable } from "@/hooks/use-resizable";
import { showVersion, useShownVersion } from "@/stores/shown-version";
import { TEXT_NAME, type TextKey, textOf } from "@/stores/texts";
import { attempt, notifyHint } from "@/stores/toasts";
import { VersionPage } from "../versions/version-page";
import { useOverPage } from "./use-over-page";
import { VersionRow } from "./version-row";

export interface EarlierText {
  id: number;
  /** Its first words. */
  opening: string;
  /** How it was made. */
  about?: string;
  /** When. */
  date: string;
}

export interface VersionsPanelProps {
  /** The text they are of. */
  textKey: TextKey;
  /** "Earlier summaries" */
  label: string;
  /** Null until they are known. */
  versions: EarlierText[] | null;
  /** Instead of the list, when there is nothing in it. */
  none?: string;
  open: boolean;
  /** All that one of them says. */
  onRead: (id: number) => Promise<unknown>;
  onRestore: (id: number) => Promise<unknown>;
  onClose: () => void;
}

const WIDTH = { key: "versions-width", initial: 300, min: 260, max: 440, side: "left" } as const;

/** Earlier states of a text beside it. It stays open, so that one after the other can be read. */
export function VersionsPanel({ textKey, label, versions, none, open, onRead, onRestore, onClose }: VersionsPanelProps) {
  const max = Math.min(WIDTH.max, usePanelMax());
  const { width, handle } = useResizable({ ...WIDTH, max });
  const panel = useRef<HTMLElement>(null);
  const over = useOverPage(panel);
  const shown = useShownVersion((s) => (s.shown?.key === textKey ? s.shown : null));
  const reading = shown !== null;
  // Also when the buttons above an earlier text are gone with it.
  useEffect(() => {
    if (open && !reading) panel.current?.focus({ preventScroll: true });
  }, [open, reading]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    event.preventDefault();
    onClose();
  };
  const show = ({ id, date }: EarlierText) => {
    // The words would go on into a text that is out of sight.
    if (useDictationHere.getState().field === textKey) return notifyHint("Finish dictating first.");
    const title = `${TEXT_NAME[textOf(textKey).part]} from ${date}`;
    void attempt(() => showVersion({ key: textKey, id, title, onRestore: () => onRestore(id), onClose }, () => onRead(id)));
  };
  return (
    <SidePanel
      ref={panel}
      aria-label={label}
      widthLabel="Width of the list"
      open={open}
      width={width}
      handle={handle}
      onKeyDown={onKeyDown}
    >
      <div className="flex min-w-0 flex-1 flex-col">
        <PanelHeader title={label}>
          <PanelTool icon={X} label="Close" keys="Esc" onClick={onClose} />
        </PanelHeader>
        {over && shown ? (
          <VersionPage version={shown} className="min-h-0 flex-1 overflow-y-auto px-4 pb-4" />
        ) : (
          <div className="min-h-0 flex-1 overflow-y-auto px-2 pb-4">
            <p className="px-2 pb-3 text-caption text-muted">
              {versions?.length === 0 ? none : "Choose one to read it. Nothing changes until you bring it back."}
            </p>
            <ul onKeyDown={onArrowKeys} className="space-y-0.5">
              {versions?.map((version) => (
                <VersionRow key={version.id} version={version} shown={version.id === shown?.id} onShow={() => show(version)} />
              ))}
            </ul>
          </div>
        )}
      </div>
    </SidePanel>
  );
}
