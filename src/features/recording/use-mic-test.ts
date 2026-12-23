import { useEffect, useRef, useState } from "react";
import { api, toAppError } from "@/services/api";
import type { AppError, TrackLevel, TrackSource } from "@/types";
import { newSource } from "@/lib/sources";

const POLL_MS = 100;
/** The backend already waits before calling a track silent, but starts out silent. */
const SILENT_AFTER_MS = 1500;

// The backend runs one microphone test at a time, so starts and stops are
// queued here to reach it in order even when the selection changes quickly.
let queue: Promise<unknown> = Promise.resolve();

function enqueue<T>(run: () => Promise<T>): Promise<T> {
  const next = queue.then(run);
  queue = next.catch(() => undefined);
  return next;
}

const stopTest = () => enqueue(api.stopMicTest).catch(() => undefined);

export interface MicTest {
  /** The level of each source, by its position in `sources`. */
  levels: (TrackLevel | undefined)[];
  /** Whether each source has been silent for a while. */
  silent: boolean[];
  error: AppError | null;
  /** Releases the microphones; resolves once they are free. */
  stop: () => Promise<unknown>;
}

const IDLE = { levels: [], silent: [], error: null };

/** Tests the sources while `enabled`, and always stops on unmount. */
export function useMicTest(sources: TrackSource[], enabled: boolean): MicTest {
  const [state, setState] = useState<Omit<MicTest, "stop">>(IDLE);
  const cancel = useRef<(() => void) | null>(null);
  const key = JSON.stringify(sources.map((s) => s.deviceId));

  useEffect(() => {
    // Channels are averaged, so each microphone has one level at its own index.
    const tested = (JSON.parse(key) as string[]).map(newSource);
    if (!enabled || tested.length === 0) return;

    let active = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const silentSince = new Map<number, number>();

    const poll = async () => {
      const all = await api.micTestLevels();
      if (!active) return;
      const now = Date.now();
      const levels = tested.map((_, index) => all.find((level) => level.index === index));
      const silent = levels.map((level, index) => {
        if (!level?.silent) {
          silentSince.delete(index);
          return false;
        }
        const since = silentSince.get(index) ?? now;
        silentSince.set(index, since);
        return now - since >= SILENT_AFTER_MS;
      });
      setState({ levels, silent, error: null });
      timer = setTimeout(run, POLL_MS);
    };
    const fail = (cause: unknown) => {
      if (active) setState({ ...IDLE, error: toAppError(cause) });
    };
    const run = () => void poll().catch(fail);

    enqueue(() => api.startMicTest(tested)).then(() => active && run(), fail);
    cancel.current = () => {
      active = false;
      clearTimeout(timer);
    };
    return () => {
      cancel.current?.();
      cancel.current = null;
      setState(IDLE);
      void stopTest();
    };
  }, [key, enabled]);

  const stop = () => {
    cancel.current?.();
    return stopTest();
  };
  return { ...state, stop };
}
