import { attempt, notify } from "@/stores/toasts";

/** Copies text and says so. */
export async function copyText(text: string, done: string): Promise<void> {
  const copied = await attempt(async () => {
    await navigator.clipboard.writeText(text);
    return true;
  });
  if (copied) notify(done);
}
