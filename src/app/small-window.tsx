import { type ReactNode, useEffect } from "react";
import { connectSmall, type SmallWindowLife } from "@/app/small-bootstrap";
import { ScreenGuard } from "@/components/screen-guard";
import { Brief } from "@/components/ui/brief";
import { Toaster } from "@/components/ui/toaster";
import { TooltipProvider } from "@/components/ui/tooltip";
import { DictationWindow } from "@/features/dictation/dictation-window";
import { DropCover } from "@/features/import/drop-cover";
import { useAudioDrop } from "@/features/import/use-audio-drop";
import { useTheme } from "@/hooks/use-theme";
import { watchScrolling } from "@/lib/scrolling";
import { useSettings } from "@/stores/settings";

interface SmallWindowProps {
  /** Stays the same object. */
  life: SmallWindowLife;
  children: ReactNode;
}

/** What surrounds the page of the Notetaker and of Quick Notes: the frame, messages and events. */
export function SmallWindow({ life, children }: SmallWindowProps) {
  const appearance = useSettings((s) => s.settings?.appearance);
  useEffect(() => connectSmall(life), [life]);
  useEffect(watchScrolling, []);
  useAudioDrop();
  useTheme(appearance ?? "system");
  return (
    <TooltipProvider delayDuration={500}>
      <ScreenGuard>{children}</ScreenGuard>
      <DropCover />
      <DictationWindow />
      <Toaster />
      <Brief />
    </TooltipProvider>
  );
}
