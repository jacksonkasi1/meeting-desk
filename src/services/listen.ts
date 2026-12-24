import { listen } from "@tauri-apps/api/event";
import { windowLabel } from "@/services/window-label";

/**
 * Subscribes to an event for everybody or for this window, and returns a
 * synchronous unsubscribe. Without a target the page would also get what Rust
 * sends to the other windows, such as words dictated into one of them.
 */
export function listenHere<T>(event: string, handler: (payload: T) => void): () => void {
  let active = true;
  const pending = listen<T>(
    event,
    ({ payload }) => {
      if (active) handler(payload);
    },
    { target: windowLabel() },
  );
  // Without a backend there is nothing to unsubscribe from.
  pending.catch(() => undefined);
  return () => {
    active = false;
    void pending.then((unlisten) => unlisten()).catch(() => undefined);
  };
}
