import { useId } from "react";
import { Allowed } from "@/components/allowed";
import { Button } from "@/components/ui/button";
import { Row } from "@/components/ui/rows";
import { OpenSystemSettings } from "@/features/recording/permission-note";
import { type Access, askFor } from "@/services/access";
import { attempt } from "@/stores/toasts";
import type { MicPermission } from "@/types";

interface AccessRowProps {
  access: Access;
  title: string;
  /** What a person gets from it. */
  why: string;
  /** Null until macOS has answered. */
  permission: MicPermission | null;
  refresh: () => Promise<void>;
}

/** One thing macOS has to allow. It is asked for only when its button is pressed. */
export function AccessRow({ access, title, why, permission, refresh }: AccessRowProps) {
  const allow = async () => {
    await attempt(() => askFor(access));
    await refresh();
  };
  const denied = permission === "denied";
  const nameId = useId();
  return (
    <Row
      title={<span id={nameId}>{title}</span>}
      description={
        <>
          <p>{why}</p>
          {denied && (
            <p role="status" className="mt-0.5 text-warn-text">
              It is off in System Settings. Turn it on for Meeting Desk there, then come back.
            </p>
          )}
        </>
      }
    >
      {permission === "granted" && <Allowed />}
      {permission === "not_determined" && (
        <Button aria-describedby={nameId} onClick={() => void allow()}>
          Allow…
        </Button>
      )}
      {denied && <OpenSystemSettings access={access} />}
    </Row>
  );
}
