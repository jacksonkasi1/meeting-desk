import { notifyDone } from "@/stores/brief";
import { attempt } from "@/stores/toasts";

/** Copies text and says so, everywhere in the same way. Resolves to whether it worked. */
export async function copied(text: string): Promise<boolean> {
  const done = await attempt(async () => {
    await navigator.clipboard.writeText(text);
    return true;
  });
  if (done) notifyDone("Copied");
  return done ?? false;
}

/** For menus and shortcuts; a button is a `CopyButton`. */
export async function copyText(text: string): Promise<void> {
  await copied(text);
}
