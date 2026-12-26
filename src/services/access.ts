import { api } from "@/services/api";
import type { MicPermission } from "@/types";

/** What macOS has to allow: the microphone, the sound of the Mac itself, or reading its Calendar. */
export type Access = "microphone" | "computer" | "calendar";

/** What a recording can need. */
export type RecordingAccess = Exclude<Access, "calendar">;

interface AccessCalls {
  read: () => Promise<MicPermission>;
  request: () => Promise<MicPermission>;
  openSettings: () => Promise<unknown>;
}

export const ACCESS: Record<Access, AccessCalls> = {
  microphone: {
    read: api.micPermission,
    request: api.requestMicPermission,
    openSettings: api.openMicSettings,
  },
  computer: {
    read: api.computerSoundPermission,
    request: api.requestComputerSoundPermission,
    openSettings: api.openComputerSoundSettings,
  },
  calendar: {
    read: api.calendarPermission,
    request: api.requestCalendarPermission,
    openSettings: api.openCalendarSettings,
  },
};

/** The permission, asking the person only if they have not decided yet. */
export async function askFor(access: Access, onAsk?: () => void): Promise<MicPermission> {
  const permission = await ACCESS[access].read();
  if (permission !== "not_determined") return permission;
  onAsk?.();
  return ACCESS[access].request();
}
