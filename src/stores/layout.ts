import { create } from "zustand";

const KEY = "sidebar-collapsed";

interface LayoutState {
  /** Shows only the icons of the sidebar. Remembered on this Mac. */
  collapsed: boolean;
  toggleSidebar: () => void;
}

export const useLayout = create<LayoutState>((set, get) => ({
  collapsed: localStorage.getItem(KEY) === "true",
  toggleSidebar: () => {
    const collapsed = !get().collapsed;
    localStorage.setItem(KEY, String(collapsed));
    set({ collapsed });
  },
}));
