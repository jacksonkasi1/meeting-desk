const plain = (name: string) => name.trim().toLowerCase();

/** Whether the folder is created by the change. Names ignore upper and lower case. */
export const isNewFolder = (name: string, folders: { name: string }[]): boolean =>
  !folders.some((folder) => plain(folder.name) === plain(name));
