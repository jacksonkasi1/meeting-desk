import { DictationsScreen } from "@/features/dictations/dictations-screen";
import { MeetingsScreen } from "@/features/meetings/meetings-screen";
import { ModelsScreen } from "@/features/models/models-screen";
import { QueueScreen } from "@/features/queue/queue-screen";
import { RecordingScreen } from "@/features/recording/recording-screen";
import { SettingsScreen } from "@/features/settings/settings-screen";
import { TranscriptScreen } from "@/features/transcript/transcript-screen";
import { TrashScreen } from "@/features/trash/trash-screen";
import { useNav } from "@/stores/nav";

export function Screen() {
  const route = useNav((s) => s.route);
  switch (route.name) {
    case "meetings":
      return <MeetingsScreen />;
    case "recording":
      return <RecordingScreen />;
    case "transcript":
      return <TranscriptScreen key={route.id} meetingId={route.id} find={route.find} />;
    case "assistant":
      return null; // It has a place of its own beside the screens.
    case "queue":
      return <QueueScreen />;
    case "dictations":
      return <DictationsScreen />;
    case "trash":
      return <TrashScreen />;
    case "models":
      return <ModelsScreen show={route.show} />;
    case "settings":
      return <SettingsScreen tab={route.tab ?? "general"} />;
  }
}
