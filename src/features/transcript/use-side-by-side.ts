import { useCallback, useEffect, useState } from "react";
import { useOptionCommand } from "@/hooks/use-option-command";

const STORAGE_KEY = "workspace-side-by-side";
const SPLIT_MIN_PX = 900;
/** As `--container-wide`. */
const MOST_PX = 1200;

export interface SideBySide {
  /** True when the workspace is wide enough to offer side-by-side thoughts. */
  wide: boolean;
  /** The remembered preference on this Mac (layout flag only, never meeting content). */
  preferred: boolean;
  /** Whether the side-by-side thoughts pane is currently shown. */
  active: boolean;
  toggle: () => void;
  /** How wide the two parts are together. */
  room: number;
}

function readPreference(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === "true";
  } catch {
    return false;
  }
}

/** The first part goes on the workspace as its ref, to know its width. */
export function useSideBySide(): [(element: HTMLDivElement | null) => void, SideBySide] {
  const [element, measured] = useState<HTMLDivElement | null>(null);
  const [preferred, setPreferred] = useState(readPreference);
  const [room, setRoom] = useState(MOST_PX);
  const wide = room >= SPLIT_MIN_PX;

  useEffect(() => {
    if (!element) return;
    const measure = () => setRoom(Math.min(element.clientWidth, MOST_PX));
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [element]);

  const toggle = useCallback(() => {
    setPreferred((prev) => {
      const next = !prev;
      try {
        localStorage.setItem(STORAGE_KEY, String(next));
      } catch {
        // Storage may be unavailable; keep the choice for this session.
      }
      return next;
    });
  }, []);

  useOptionCommand("S", wide, toggle);

  return [measured, { wide, preferred, active: wide && preferred, toggle, room }];
}
