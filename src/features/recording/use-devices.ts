import { useCallback, useState } from "react";
import { usePolling } from "@/hooks/use-polling";
import { api, toAppError } from "@/services/api";
import type { AppError, InputDevice, MicPermission } from "@/types";

export interface Devices {
  permission: MicPermission | null;
  devices: InputDevice[] | null;
  error: AppError | null;
  requestPermission: () => Promise<void>;
}

export function useDevices(): Devices {
  const [state, setState] = useState<Omit<Devices, "requestPermission">>({
    permission: null,
    devices: null,
    error: null,
  });

  const refresh = useCallback(async () => {
    try {
      const permission = await api.micPermission();
      const devices = permission === "granted" ? await api.listInputDevices() : null;
      setState({ permission, devices, error: null });
    } catch (cause) {
      setState((s) => ({ ...s, error: toAppError(cause) }));
    }
  }, []);

  // There is no device event, so plugging in a microphone is found by asking.
  usePolling(refresh);

  const requestPermission = async () => {
    try {
      await api.requestMicPermission();
    } catch (cause) {
      setState((s) => ({ ...s, error: toAppError(cause) }));
      return;
    }
    await refresh();
  };

  return { ...state, requestPermission };
}
