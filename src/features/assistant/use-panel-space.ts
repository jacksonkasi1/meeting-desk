import { useSyncExternalStore } from "react";
import { closeAssistant, useAssistant } from "@/stores/assistant";
import { calendarShowing, useCalendar, useCalendarShowing } from "@/stores/calendar";
import { useLayout } from "@/stores/layout";
import { useNav } from "@/stores/nav";
import { hidePanel, useSidePanel } from "@/stores/side-panel";

/** As `--spacing-sidebar`, `--spacing-rail` and the gaps between the page and the panel. */
const SIDEBAR = 224;
const RAIL = 44;
const GAPS = 0;
/** As `--spacing-calendar`. */
const CALENDAR = 270;
/** What a page keeps beside the panel: comfortable, and the least that works. */
const PAGE = 520;
const PAGE_MIN = 420;

export const PANEL = { initial: 400, min: 340, max: 720 };

function onResize(changed: () => void): () => void {
  window.addEventListener("resize", changed);
  return () => window.removeEventListener("resize", changed);
}

/**
 * The panel never covers the page, where the button that stops a recording is.
 * In a narrow window the sidebar shrinks to its icons instead.
 */
export function panelSpace(windowWidth: number, collapsed: boolean): { rail: boolean; max: number } {
  const beside = windowWidth - SIDEBAR - GAPS - PAGE;
  const rail = collapsed || beside < PANEL.min;
  const room = rail ? windowWidth - RAIL - GAPS - PAGE_MIN : beside;
  return { rail, max: Math.max(PANEL.min, Math.min(PANEL.max, room)) };
}

/** The calendar beside the meetings is narrow, but in a small window it too needs the room of the names. */
export const calendarRail = (windowWidth: number): boolean => windowWidth - SIDEBAR - CALENDAR < PAGE;

/** How wide the panel may be. */
export function usePanelMax(): number {
  const width = useSyncExternalStore(onResize, () => window.innerWidth);
  return panelSpace(width, useLayout((s) => s.collapsed)).max;
}

/** Whether the sidebar shows only its icons: as chosen, or to make room for the panel. */
export function useRail(): boolean {
  const width = useSyncExternalStore(onResize, () => window.innerWidth);
  const collapsed = useLayout((s) => s.collapsed);
  const assistant = useAssistant((s) => s.open);
  const other = useSidePanel((s) => s.owner !== null);
  const full = useNav((s) => s.route.name === "assistant");
  const calendar = useCalendarShowing();
  if ((assistant || other) && !full) return panelSpace(width, collapsed).rail;
  return collapsed || (calendar && calendarRail(width));
}

/** Hides or shows the names in the sidebar. Without room for both, the panel gives way. */
export function toggleSidebar(): void {
  const { collapsed, setCollapsed } = useLayout.getState();
  const open = useAssistant.getState().open || useSidePanel.getState().owner !== null;
  const beside = open && useNav.getState().route.name !== "assistant";
  const squeezed = beside && panelSpace(window.innerWidth, false).rail;
  if (!collapsed && calendarShowing() && calendarRail(window.innerWidth)) {
    // The names come back, and the calendar gives them its room.
    useCalendar.getState().setOpen(false);
  } else if (squeezed) {
    hidePanel();
    if (useAssistant.getState().open) closeAssistant();
    setCollapsed(false);
  } else setCollapsed(!collapsed);
}
