import { api } from "@/services/api";
import type { MicPermission } from "@/types";

/** What macOS has to allow: the microphone, or the sound of the Mac itself. */
export type Access = "microphone" | "computer";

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
};

/** The permission, asking the person only if they have not decided yet. */
export async function askFor(access: Access, onAsk?: () => void): Promise<MicPermission> {
  const permission = await ACCESS[access].read();
  if (permission !== "not_determined") return permission;
  onAsk?.();
  return ACCESS[access].request();
}
