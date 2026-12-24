import { create } from "zustand";

const KEY = "sidebar-collapsed";

interface LayoutState {
  /** Shows only the icons of the sidebar. Remembered on this Mac. */
  collapsed: boolean;
  setCollapsed: (collapsed: boolean) => void;
}

export const useLayout = create<LayoutState>((set) => ({
  collapsed: localStorage.getItem(KEY) === "true",
  setCollapsed: (collapsed) => {
    localStorage.setItem(KEY, String(collapsed));
    set({ collapsed });
  },
}));
