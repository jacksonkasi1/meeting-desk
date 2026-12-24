import type { LibraryChange } from "@/types";

const same = (a: string | null, b: string | null) => a?.trim().toLowerCase() === b?.trim().toLowerCase();

/** Leaves out what would change nothing. */
export function realChanges(changes: LibraryChange[]): LibraryChange[] {
  return changes
    .map((change) => ({
      ...change,
      newTitle: change.newTitle === change.currentTitle ? null : change.newTitle,
      newFolder: same(change.newFolder, change.currentFolder) ? null : change.newFolder,
    }))
    .filter((change) => change.newTitle || change.newFolder);
}

/** Whether the folder is created by the change. Names ignore upper and lower case. */
export const isNewFolder = (name: string, folders: { name: string }[]): boolean =>
  !folders.some((folder) => same(folder.name, name));
