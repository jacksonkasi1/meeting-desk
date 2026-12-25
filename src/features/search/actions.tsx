import { AudioLines, Cpu, FileUp, MessageCircle, Mic, Plug, Settings, StickyNote, Trash2 } from "lucide-react";
import type { ReactNode } from "react";
import { chooseAudio } from "@/features/import/receive";
import { windows } from "@/services/windows";
import { expandAssistant } from "@/stores/assistant";
import { go, startRecording } from "@/stores/nav";
import { attempt } from "@/stores/toasts";

export interface SearchAction {
  id: string;
  label: string;
  icon: ReactNode;
  shortcut?: string;
  run: () => void;
}

/** What can be started from the search by its name. */
export const ACTIONS: SearchAction[] = [
  { id: "record", label: "Start Recording", icon: <Mic />, shortcut: "⌘N", run: startRecording },
  { id: "import", label: "Import Audio", icon: <FileUp />, shortcut: "⌘O", run: () => void chooseAudio() },
  { id: "ask", label: "Ask", icon: <MessageCircle />, shortcut: "⌘J", run: expandAssistant },
  { id: "note", label: "Quick Notes", icon: <StickyNote />, run: () => void attempt(() => windows.openQuickNotes(null)) },
  { id: "dictations", label: "Dictations", icon: <Mic />, run: () => go({ name: "dictations" }) },
  { id: "models", label: "AI Models", icon: <Cpu />, run: () => go({ name: "models" }) },
  { id: "trash", label: "Trash", icon: <Trash2 />, run: () => go({ name: "trash" }) },
  { id: "connect-online", label: "Connect Codex or Antigravity", icon: <Plug />, run: () => go({ name: "settings", tab: "apps" }) },
  { id: "voice", label: "Voice to Text", icon: <AudioLines />, run: () => go({ name: "models", show: "speech" }) },
  { id: "settings", label: "Settings", icon: <Settings />, shortcut: "⌘,", run: () => go({ name: "settings" }) },
];
