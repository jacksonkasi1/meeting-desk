import { plural } from "@/lib/format";
import { isDialogOpen } from "@/lib/open-dialog";
import { api } from "@/services/api";
import { addFiles } from "@/stores/imports";
import { go, type Route, useNav } from "@/stores/nav";
import { attempt, notify } from "@/stores/toasts";

/** Screens a person is in the middle of something on. */
const STAY: Route["name"][] = ["recording", "transcript"];

const show = () => go({ name: "meetings" });

/** Adds files at once and shows them, without taking anyone from their work. */
export function receive(paths: string[]): void {
  if (paths.length === 0) return;
  addFiles(paths);
  const { route } = useNav.getState();
  if (route.name === "meetings") return;
  const message = `Adding ${plural(paths.length, "file")}`;
  // Leaving the screen would close the dialog and lose what is in it.
  if (isDialogOpen()) notify(message);
  else if (STAY.includes(route.name)) notify(message, { label: "Show", run: show });
  else show();
}

let choosing = false;

export async function chooseAudio(): Promise<void> {
  if (choosing) return;
  choosing = true;
  const paths = await attempt(api.pickAudioFiles);
  choosing = false;
  receive(paths ?? []);
}
