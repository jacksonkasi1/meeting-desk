import { AudioLines, Lock, type LucideIcon, Mic } from "lucide-react";
import { AppIcon } from "@/components/app-icon";
import { IconTile } from "@/components/icon-tile";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { useSetup } from "@/stores/setup";
import { SetupPage } from "./setup-page";

const GIVES: [LucideIcon, string][] = [
  [Mic, "Record a meeting, then read what was said and who said it."],
  [AudioLines, "Speak instead of typing, in any app, with one shortcut."],
  [Lock, "Everything stays on this Mac. An online service is used only if you turn one on."],
];

/** What the app is for, and what the next few steps do. */
export function WelcomeStep() {
  const show = useSetup((s) => s.show);
  const finish = useSetup((s) => s.finish);
  return (
    <SetupPage
      step="welcome"
      title="Welcome to Meeting Desk"
      text="A few steps make it ready: what macOS has to allow, who writes down your words, and a first dictation."
      actions={
        <>
          <Button variant="ghost" onClick={finish}>
            Skip Setup
          </Button>
          <Button variant="primary" onClick={() => show("permissions")}>
            Get Started
          </Button>
        </>
      }
    >
      <AppIcon className="mb-6 size-14 animate-pop-in" />
      <Card className="px-4 py-1">
        <ul className="divide-y divide-line">
          {GIVES.map(([icon, text]) => (
            <li key={text} className="group flex items-center gap-3 py-3">
              <IconTile icon={icon} />
              <span>{text}</span>
            </li>
          ))}
        </ul>
      </Card>
      <p className="mt-4 px-1 text-label text-muted">
        Every step can be skipped. You can open this setup again in Settings, under General.
      </p>
    </SetupPage>
  );
}
