import { Allowed } from "@/components/allowed";
import { Button } from "@/components/ui/button";
import { Row } from "@/components/ui/rows";
import type { AccessibilityState } from "@/types";

interface TypingRowProps {
  /** Null until macOS has answered. */
  access: AccessibilityState | null;
  onAllow: () => void;
}

function explain({ allowed, wasAllowed }: AccessibilityState): string {
  if (allowed) return "What you dictate is written where the cursor is, in any app.";
  if (wasAllowed) return "After an update macOS asks again. Press Allow, then switch Meeting Desk on in the list.";
  return "Until macOS allows it under Accessibility, your words are copied and you press ⌘V.";
}

/** What macOS calls Accessibility, by what a person gets from it. */
export function TypingRow({ access, onAllow }: TypingRowProps) {
  if (!access) return null;
  return (
    <Row title="Type into other apps" description={explain(access)}>
      {access.allowed ? (
        <Allowed />
      ) : (
        <Button onClick={onAllow}>Allow…</Button>
      )}
    </Row>
  );
}
