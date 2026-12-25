import { useEffect, useRef, useState } from "react";
import { RowGroup } from "@/components/ui/rows";
import { TypingRow } from "@/features/settings/typing-row";
import { AccessRow } from "./access-row";
import { MicCheck } from "./mic-check";
import { SetupPage } from "./setup-page";
import { usePermissions } from "./use-permissions";

/**
 * A button that was pressed is gone once macOS allows it. The keyboard goes
 * on to the next thing to press, and not back to the start of the window.
 */
function useKeyboardGoesOn(allowed: number) {
  const group = useRef<HTMLDivElement>(null);
  const before = useRef(allowed);
  useEffect(() => {
    if (allowed === before.current) return;
    before.current = allowed;
    if (document.activeElement !== document.body) return;
    const next = group.current?.querySelector<HTMLElement>("button:not(:disabled)");
    (next ?? document.querySelector<HTMLElement>("footer button:last-of-type"))?.focus({ preventScroll: true });
  }, [allowed]);
  return group;
}

/** What macOS has to allow, each with what it is for and how it stands now. */
export function PermissionsStep() {
  const { microphone, computer, typing, allowTyping } = usePermissions();
  // System Settings is open for it. What is switched on there shows here by itself.
  const [away, setAway] = useState(false);
  const hears = microphone.permission === "granted";
  const allowed = [hears, computer.permission === "granted", typing?.allowed].filter(Boolean).length;
  const rows = useKeyboardGoesOn(allowed);
  return (
    <SetupPage
      step="permissions"
      title="Allow what Meeting Desk needs"
      text="macOS asks you once for each. Nothing is asked before you press its button, and you can change it later in System Settings."
      // Only the microphone holds a person up.
      done={hears}
    >
      <div ref={rows}>
        <RowGroup title="Needed">
          <AccessRow
            access="microphone"
            title="Microphone"
            why="To record your voice in meetings, and to dictate."
            {...microphone}
          />
          {hears && <MicCheck />}
        </RowGroup>
        <RowGroup title="Optional">
          <AccessRow
            access="computer"
            title="Sound of other people on calls"
            why="Records what your Mac plays, such as Google Meet or Zoom, so the others are in the transcript too."
            {...computer}
          />
          <TypingRow
            access={typing}
            onAllow={() => {
              setAway(true);
              void allowTyping();
            }}
          />
        </RowGroup>
        {away && typing && !typing.allowed && (
          <p role="status" className="-mt-4 animate-fade-in px-1 text-label text-muted">
            Switch Meeting Desk on in the list that macOS shows, then come back. This page notices by itself.
          </p>
        )}
      </div>
    </SetupPage>
  );
}
