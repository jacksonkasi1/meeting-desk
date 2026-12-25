import { FileUp, Mic, SlidersHorizontal } from "lucide-react";
import type { MenuGroups } from "@/components/ui/menu-items";
import { SplitButton } from "@/components/ui/split-button";
import { chooseAudio } from "@/features/import/receive";
import { go, startRecording } from "@/stores/nav";
import { useRecordOffer } from "@/stores/record-offer";

/** The other ways a meeting gets here, and what a recording starts with. */
const startActions = (offered: boolean): MenuGroups => [
  [
    // The main part does something else on this page, so the usual start moves here.
    offered && { id: "start", label: "Start a New Recording", icon: <Mic />, shortcut: "⌘N", run: startRecording },
    { id: "import", label: "Import Audio…", icon: <FileUp />, shortcut: "⌘O", run: () => void chooseAudio() },
  ],
  [
    {
      id: "setup",
      label: "Recording Settings…",
      icon: <SlidersHorizontal />,
      run: () => go({ name: "settings", tab: "recording" }),
    },
  ],
];

/**
 * Record, with a small arrow for the other ways to start. It stands in the top
 * bar of every page; the control of a running recording takes its place.
 */
export function RecordButton() {
  const offer = useRecordOffer((s) => s.offer);
  const label = offer?.label ?? "Start Recording";
  return (
    <div className="ml-2 flex animate-fade-in">
      <SplitButton
        onClick={offer?.run ?? startRecording}
        hint={label}
        shortcut={offer ? undefined : "⌘N"}
        menuLabel="More ways to start"
        groups={() => startActions(offer !== null)}
      >
        <Mic /> {label}
      </SplitButton>
    </div>
  );
}
