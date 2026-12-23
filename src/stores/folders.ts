import { create } from "zustand";
import { latestOnly } from "@/lib/latest";
import { api, toAppError } from "@/services/api";
import type { AppError, Folder } from "@/types";

interface FoldersState {
  folders: Folder[] | null;
  error: AppError | null;
  load: () => Promise<void>;
}

const request = latestOnly();

export const useFolders = create<FoldersState>((set) => ({
  folders: null,
  error: null,
  load: async () => {
    const newest = request();
    try {
      const folders = await api.listFolders();
      if (newest()) set({ folders, error: null });
    } catch (cause) {
      if (newest()) set({ error: toAppError(cause) });
    }
  },
}));

export const useFolder = (id: string | null) =>
  useFolders((s) => s.folders?.find((folder) => folder.id === id));
