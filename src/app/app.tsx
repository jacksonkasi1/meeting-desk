import { useEffect } from "react";
import { connect } from "@/app/bootstrap";
import { Screen } from "@/app/screen";
import { Sidebar } from "@/app/sidebar";
import { TopBar } from "@/app/top-bar";
import { useShortcuts } from "@/app/use-shortcuts";
import { ScreenGuard } from "@/components/screen-guard";
import { SidePanelSlot } from "@/components/side-panel-slot";
import { Brief } from "@/components/ui/brief";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { Toaster } from "@/components/ui/toaster";
import { TooltipProvider } from "@/components/ui/tooltip";
import { Assistant } from "@/features/assistant/assistant";
import { SelectionPop } from "@/features/assistant/selection-pop";
import { CallNotice } from "@/features/calls/call-notice";
import { DictationWindow } from "@/features/dictation/dictation-window";
import { HelpDialog } from "@/features/help/help-dialog";
import { DropCover } from "@/features/import/drop-cover";
import { useAudioDrop } from "@/features/import/use-audio-drop";
import { SearchDialog } from "@/features/search/search-dialog";
import { usePageFocus } from "@/hooks/use-page-focus";
import { useTheme } from "@/hooks/use-theme";
import { watchScrolling } from "@/lib/scrolling";
import { useNav } from "@/stores/nav";
import { useSettings } from "@/stores/settings";

export function App() {
  const settings = useSettings((s) => s.settings);
  const error = useSettings((s) => s.error);
  const load = useSettings((s) => s.load);
  const alone = useNav((s) => s.route.name === "assistant");
  const page = useNav((s) => ("id" in s.route ? s.route.id : s.route.name));
  const main = usePageFocus(page);
  useEffect(connect, []);
  useEffect(watchScrolling, []);
  useShortcuts();
  useAudioDrop();
  useTheme(settings?.appearance ?? "system");

  if (!settings) {
    return (
      <div data-tauri-drag-region className="flex h-full items-center justify-center p-8">
        {error && (
          <ErrorNote
            error={error}
            className="max-w-md"
            action={<Button size="sm" onClick={() => void load()}>Try again</Button>}
          />
        )}
      </div>
    );
  }
  return (
    <TooltipProvider delayDuration={500}>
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
      <DictationWindow />
      <Toaster />
      <Brief />
    </TooltipProvider>
  );
}

function Dialogs() {
  const dialog = useNav((s) => s.dialog);
  const open = useNav((s) => s.open);
  if (dialog === "help") return <HelpDialog onClose={() => open(null)} />;
  return dialog === "search" && <SearchDialog onClose={() => open(null)} />;
}
