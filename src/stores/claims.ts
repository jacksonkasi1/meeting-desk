import { on } from "@/services/api";
import { windowLabel } from "@/services/window-label";
import { windows } from "@/services/windows";

/**
 * Which texts this window may write. The same notes can be open in several
 * windows, each of which believes that what it has is the newest, so one at a
 * time writes them. Rust keeps who that is; this is what this window knows.
 */
const held = new Set<string>();
const claiming = new Map<string, Promise<void>>();
/** Not answered yet. A claim that overtook one would be taken away by it. */
const releasing = new Map<string, Promise<void>>();
/** Rust tells everybody about a release, also the window that did it. */
const own = new Map<string, number>();

export const holdsText = (key: string): boolean => held.has(key);

async function ask(key: string): Promise<void> {
  await releasing.get(key);
  await windows.claimNotes(key);
  held.add(key);
}

/** Waits until the window that had it has saved, two seconds at most. */
export function claimText(key: string): Promise<void> {
  if (held.has(key)) return Promise.resolve();
  const asked = claiming.get(key) ?? ask(key).finally(() => claiming.delete(key));
  claiming.set(key, asked);
  return asked;
}

export function releaseText(key: string): Promise<void> {
  if (!held.delete(key)) return releasing.get(key) ?? Promise.resolve();
  own.set(key, (own.get(key) ?? 0) + 1);
  const asked = windows
    .releaseNotes(key)
    .then(
      () => undefined,
      () => undefined,
    )
    .finally(() => releasing.delete(key));
  releasing.set(key, asked);
  return asked;
}

/** `taken` when another window wants a text of this one, `free` when it leaves one. */
export function watchClaims(taken: (key: string) => void, free: (key: string) => void): () => void {
  const subscriptions = [
    on("notes-claimed", ({ key, window }) => {
      if (window !== windowLabel() && held.has(key)) taken(key);
    }),
    on("notes-released", (key) => {
      const mine = own.get(key) ?? 0;
      if (mine === 0) return free(key);
      if (mine > 1) own.set(key, mine - 1);
      else own.delete(key);
    }),
  ];
  return () => subscriptions.forEach((unsubscribe) => unsubscribe());
}

/** For tests, where one window follows another. */
export function forgetClaims(): void {
  [held, claiming, releasing, own].forEach((known) => known.clear());
}
