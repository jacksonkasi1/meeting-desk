import { useEffect } from "react";
import { connect } from "@/app/bootstrap";
import { Desk } from "@/app/desk";
import { ScreenGuard } from "@/components/screen-guard";
import { Brief } from "@/components/ui/brief";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { Toaster } from "@/components/ui/toaster";
import { TooltipProvider } from "@/components/ui/tooltip";
import { DictationWindow } from "@/features/dictation/dictation-window";
import { useFirstRun } from "@/features/setup/first-run";
import { Setup } from "@/features/setup/setup";
import { SetupReminder } from "@/features/setup/setup-reminder";
import { useAutoUse } from "@/features/setup/use-auto-use";
import { useTheme } from "@/hooks/use-theme";
import { watchScrolling } from "@/lib/scrolling";
import { useSettings } from "@/stores/settings";

/** Starts the app, then shows the guided setup to a new person and the desk to everyone else. */
export function App() {
  const settings = useSettings((s) => s.settings);
  const error = useSettings((s) => s.error);
  const load = useSettings((s) => s.load);
  const setup = useFirstRun();
  useEffect(connect, []);
  useAutoUse();
  useEffect(watchScrolling, []);
  useTheme(settings?.appearance ?? "system");

  if (!settings || setup === undefined) {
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
      {setup ? (
        <ScreenGuard>
          <Setup step={setup} />
        </ScreenGuard>
      ) : (
        <div className="flex h-full flex-col">
          <div className="min-h-0 flex-1">
            <Desk />
          </div>
          <SetupReminder />
        </div>
      )}
      <DictationWindow />
      <Toaster />
      <Brief />
    </TooltipProvider>
  );
}
