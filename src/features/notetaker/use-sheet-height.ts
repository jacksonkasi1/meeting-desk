import { type RefObject, useEffect, useState } from "react";
import { useResizable } from "@/hooks/use-resizable";

/** The usual height of the open chat, the least that shows an answer, and the most in a tall window. */
const SHEET = { initial: 264, min: 176, max: 720 };
/** What the meeting keeps above it: its tabs and a few lines. */
const ABOVE = 120;

/**
 * The height of the chat, which a person can drag and which is remembered. It
 * never takes more of the page than leaves the meeting in view.
 */
export function useSheetHeight(sheet: RefObject<HTMLElement | null>) {
  const [room, setRoom] = useState(0);
  useEffect(() => {
    const page = sheet.current?.parentElement;
    if (!page) return;
    const observer = new ResizeObserver(() => setRoom(page.clientHeight));
    observer.observe(page);
    return () => observer.disconnect();
  }, [sheet]);
  const max = room ? Math.max(SHEET.min, Math.min(SHEET.max, room - ABOVE)) : SHEET.max;
  const { width: height, handle } = useResizable({ key: "quick-chat-height", ...SHEET, max, side: "top" });
  return { height, handle };
}
