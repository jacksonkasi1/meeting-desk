import { useEffect } from "react";
import { connect } from "@/app/bootstrap";
import { Screen } from "@/app/screen";
import { Sidebar } from "@/app/sidebar";
import { TopBar } from "@/app/top-bar";
import { useShortcuts } from "@/app/use-shortcuts";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { Toaster } from "@/components/ui/toaster";
import { TooltipProvider } from "@/components/ui/tooltip";
import { HelpDialog } from "@/features/help/help-dialog";
import { DropCover } from "@/features/import/drop-cover";
import { useAudioDrop } from "@/features/import/use-audio-drop";
import { useTheme } from "@/hooks/use-theme";
import { useNav } from "@/stores/nav";
import { useSettings } from "@/stores/settings";

export function App() {
  const settings = useSettings((s) => s.settings);
  const error = useSettings((s) => s.error);
  const load = useSettings((s) => s.load);
  useEffect(connect, []);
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
      <div className="flex h-full flex-col bg-sidebar">
        <TopBar appearance={settings.appearance} />
        <div className="flex min-h-0 flex-1 pr-2 pb-2">
          <Sidebar />
          <main className="relative min-w-0 flex-1 overflow-hidden rounded-panel border border-line bg-canvas">
            <Screen />
          </main>
        </div>
      </div>
      <Dialogs />
      <DropCover />
      <Toaster />
    </TooltipProvider>
  );
}

function Dialogs() {
  const dialog = useNav((s) => s.dialog);
  const open = useNav((s) => s.open);
  return dialog === "help" && <HelpDialog onClose={() => open(null)} />;
}
