import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Disclosure } from "@/components/ui/disclosure";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";

const SHORTCUTS: [string, string[]][] = [
  ["Start recording", ["⌘", "N"]],
  ["Pause or resume it", ["⌥", "⌘", "P"]],
  ["Import audio or video", ["⌘", "O"]],
  ["Search", ["⌘", "F"]],
  ["Summary, My notes or Transcript", ["⌘", "1", "2", "3"]],
  ["Ask the Assistant", ["⌘", "J"]],
  ["Show my notes beside a meeting", ["⌥", "⌘", "S"]],
  ["Hide or show the sidebar", ["⌘", "B"]],
  ["Hide or show the calendar", ["⌥", "⌘", "B"]],
  ["Settings", ["⌘", ","]],
  ["Undo in a transcript", ["⌘", "Z"]],
  ["Move through a list", ["↑", "↓"]],
  ["Select several meetings", ["⇧", "↓"]],
  ["Select all meetings", ["⌘", "A"]],
  ["Rename a meeting or folder", ["F2"]],
  ["Delete it", ["Delete"]],
  ["Edit the selected passage", ["Return"]],
  ["Copy, flag or play it", ["C", "F", "P"]],
];

export function HelpDialog({ onClose }: { onClose: () => void }) {
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title="Help">
      <div className="space-y-5">
        <Topic title="Record a meeting">
          Click Start Recording and it begins at once. You can rename it, or change the microphone and
          language, while it runs. Click Stop Recording when you are done.
        </Topic>
        <Topic title="Use a recording you already have">
          Click Import Audio and choose sound or video files, such as MP3, M4A, MP4 and MOV, or drop
          them on the window. They are added at once.
        </Topic>
        <Topic title="Write your own notes">
          Use My notes, while you record or later in the meeting. You can paste pictures and links.
          It saves by itself.
        </Topic>
        <Topic title="Correct a transcript">
          Open the meeting and point at any passage to play it or fix its words. Edit Speakers gives
          voices their names.
        </Topic>
        <Topic title="Summarise a meeting">
          Open it and click Summary. AI Models lists the models that can write it.
        </Topic>
        <Topic title="Ask the Assistant">
          Ask about one meeting, all of them, or anything else, such as an explanation or a letter.
          Or say what to change: titles, folders, a summary or your notes. Nothing changes until you
          apply it.
        </Topic>
        <Topic
          title="If no sound is picked up"
          action={
            <Button size="sm" onClick={() => void attempt(api.openMicSettings)}>
              Open Microphone Settings
            </Button>
          }
        >
          Make sure Meeting Desk is turned on in your Mac's microphone settings.
        </Topic>
        <Topic title="Your privacy">
          Recordings are encrypted. The internet is used only when you download an AI model, or if
          you choose an online one. Then what you ask, and the words needed to answer, are sent to
          its maker. Sound leaves this Mac only while you use an online service for voice to text.
        </Topic>
        <Disclosure label="Keyboard shortcuts">
          <Shortcuts />
        </Disclosure>
      </div>
    </Dialog>
  );
}

interface TopicProps {
  title: string;
  action?: ReactNode;
  children: ReactNode;
}

function Topic({ title, action, children }: TopicProps) {
  return (
    <section>
      <h3 className="font-medium">{title}</h3>
      <p className="mt-0.5 text-muted">{children}</p>
      {action && <div className="mt-2.5">{action}</div>}
    </section>
  );
}

function Shortcuts() {
  return (
    <dl className="space-y-2">
      {SHORTCUTS.map(([action, keys]) => (
        <div key={action} className="flex min-h-6 items-center justify-between gap-3">
          <dt>{action}</dt>
          <dd className="flex gap-1">
            {keys.map((key) => (
              <kbd
                key={key}
                className="min-w-6 rounded-control bg-press px-1.5 py-0.5 text-center font-sans text-caption"
              >
                {key}
              </kbd>
            ))}
          </dd>
        </div>
      ))}
    </dl>
  );
}
