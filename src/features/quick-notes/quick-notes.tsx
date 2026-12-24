import { useCallback, useMemo, useRef, useState } from "react";
import { type SmallWindowLife } from "@/app/small-bootstrap";
import { SmallWindow } from "@/app/small-window";
import { WindowButtons } from "@/app/window-buttons";
import { COLUMN } from "@/components/page";
import { SidePanelSlot } from "@/components/side-panel-slot";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { TextPage } from "@/features/notes/text-page";
import { PANEL } from "@/features/transcript/workspace-frame";
import { resizeWindow, showNotes, useQuickNotes } from "@/stores/quick-notes";
import { quickKey } from "@/stores/texts";
import type { QuickNoteInfo } from "@/types";
import { AttachDialog } from "./attach";
import { AttachedTo } from "./attached-to";
import { noteMenu } from "./note-menu";
import { NoteTabs } from "./note-tabs";
import { NoteTools } from "./note-tools";
import "./quick-notes.css";
import { Rail } from "./rail";
import { useFollowNotes } from "./use-follow-notes";
import { useQuickList } from "./use-quick-list";
import { useQuickShortcuts } from "./use-quick-shortcuts";

const LIFE: SmallWindowLife = { onOpen: () => void showNotes() };

/** The window for a thought that belongs to no meeting yet. */
export function QuickNotes() {
  useFollowNotes();
  return (
    <SmallWindow life={LIFE}>
      <Desk />
    </SmallWindow>
  );
}

function Desk() {
  const search = useRef<HTMLInputElement>(null);
  const list = useQuickList(search);
  const [attaching, setAttaching] = useState<string | null>(null);
  const menuFor = useCallback((note: QuickNoteInfo) => noteMenu(note, setAttaching), []);
  const large = useQuickNotes((s) => s.large);
  useQuickShortcuts(list);
  return (
    <div className="@container/desk flex h-full overflow-clip bg-sidebar">
      <Rail list={list} search={search} menuFor={menuFor} />
      <div className="flex min-w-0 flex-1 flex-col pr-2 pb-2">
        <header data-tauri-drag-region className="flex h-topbar shrink-0 items-center gap-2">
          <NoteTabs menuFor={menuFor} />
          <WindowButtons
            expandLabel={large ? "Make smaller" : "Make larger"}
            expanded={large}
            onExpand={() => void resizeWindow(!large)}
          />
        </header>
        <main className="relative flex min-h-0 flex-1 overflow-clip rounded-panel border border-line bg-canvas">
          <Note />
          <SidePanelSlot />
        </main>
      </div>
      {attaching && <AttachDialog noteId={attaching} onClose={() => setAttaching(null)} />}
    </div>
  );
}

function Note() {
  const id = useQuickNotes((s) => s.desk?.current ?? null);
  const asked = useQuickNotes((s) => s.asked);
  const size = useQuickNotes((s) => s.desk?.textSize ?? 1);
  const error = useQuickNotes((s) => (s.desk ? null : s.error));
  const tools = useMemo(() => id && <NoteTools id={id} />, [id]);
  if (error) {
    return (
      <div className="flex-1 p-4">
        <ErrorNote error={error} action={<Button size="sm" onClick={() => void showNotes()}>Try again</Button>} />
      </div>
    );
  }
  if (!id) return null;
  return (
    <div data-size={size} className="quick-page @container flex h-full min-w-0 flex-1 flex-col">
      <div className={PANEL}>
        <div className={`${COLUMN} flex min-h-full flex-col pt-4`}>
          <AttachedTo noteId={id} />
          <TextPage key={id} textKey={quickKey(id)} asked={asked} tools={tools} className="flex-1" />
        </div>
      </div>
    </div>
  );
}
