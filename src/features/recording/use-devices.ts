import { useCallback, useEffect, useState } from "react";
import { api, toAppError } from "@/services/api";
import type { AppError, InputDevice, MicPermission } from "@/types";

/** There is no device event, so plugging in a microphone is found by asking. */
const POLL_MS = 3000;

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

  useEffect(() => {
    const first = setTimeout(() => void refresh(), 0);
    const timer = setInterval(() => void refresh(), POLL_MS);
    return () => {
      clearTimeout(first);
      clearInterval(timer);
    };
  }, [refresh]);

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
