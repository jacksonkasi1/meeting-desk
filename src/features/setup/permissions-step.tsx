import { RowGroup } from "@/components/ui/rows";
import { TypingRow } from "@/features/settings/typing-row";
import { AccessRow } from "./access-row";
import { SetupPage } from "./setup-page";
import { usePermissions } from "./use-permissions";

/** What macOS has to allow, each with what it is for and how it stands now. */
export function PermissionsStep() {
  const { microphone, computer, typing, allowTyping, done } = usePermissions();
  return (
    <SetupPage
      step="permissions"
      title="Allow what Meeting Desk needs"
      text="macOS asks you once for each. Nothing is asked before you press its button, and you can change it later in System Settings."
      done={done}
    >
      <RowGroup>
        <AccessRow
          access="microphone"
          title="Microphone"
          why="To record your voice in meetings, and to dictate."
          {...microphone}
        />
        <AccessRow
          access="computer"
          title="Sound of other people on calls"
          why="Records what your Mac plays, such as Google Meet or Zoom, so the others are in the transcript too."
          {...computer}
        />
        <TypingRow access={typing} onAllow={() => void allowTyping()} />
      </RowGroup>
    </SetupPage>
  );
}
