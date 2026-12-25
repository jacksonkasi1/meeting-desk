import { Screen } from "@/app/screen";
import { Sidebar } from "@/app/sidebar";
import { TopBar } from "@/app/top-bar";
import { useShortcuts } from "@/app/use-shortcuts";
import { ScreenGuard } from "@/components/screen-guard";
import { SidePanelSlot } from "@/components/side-panel-slot";
import { Assistant } from "@/features/assistant/assistant";
import { SelectionPop } from "@/features/assistant/selection-pop";
import { CallNotice } from "@/features/calls/call-notice";
import { HelpDialog } from "@/features/help/help-dialog";
import { DropCover } from "@/features/import/drop-cover";
import { useAudioDrop } from "@/features/import/use-audio-drop";
import { SearchDialog } from "@/features/search/search-dialog";
import { usePageFocus } from "@/hooks/use-page-focus";
import { useNav } from "@/stores/nav";

/** The window as it is used every day: the bars, the page, and what lies over them. */
export function Desk() {
  const alone = useNav((s) => s.route.name === "assistant");
  const page = useNav((s) => ("id" in s.route ? s.route.id : s.route.name));
  const main = usePageFocus(page);
  useShortcuts();
  useAudioDrop();
  return (
    <>
      <div className="flex h-full flex-col overflow-clip bg-sidebar">
        <TopBar />
        <div className="flex min-h-0 flex-1">
          <Sidebar />
          {!alone && (
            <main
              ref={main}
              tabIndex={-1}
              className="relative min-w-0 flex-1 overflow-clip bg-canvas outline-none"
            >
              <ScreenGuard key={page}>
                <Screen />
              </ScreenGuard>
            </main>
          )}
          <SidePanelSlot />
          <ScreenGuard>
            <Assistant />
          </ScreenGuard>
        </div>
      </div>
      <SelectionPop />
      <Dialogs />
      <DropCover />
      <CallNotice />
    </>
  );
}

function Dialogs() {
  const dialog = useNav((s) => s.dialog);
  const open = useNav((s) => s.open);
  if (dialog === "help") return <HelpDialog onClose={() => open(null)} />;
  return dialog === "search" && <SearchDialog onClose={() => open(null)} />;
}
