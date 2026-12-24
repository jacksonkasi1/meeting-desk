import { useEffect } from "react";
import { on } from "@/services/api";
import { useImports } from "@/stores/imports";
import { onDrag, onDrop } from "./dropped";

/** Takes what is dragged over the window and dropped on it, wherever that is. */
export function useAudioDrop(): void {
  useEffect(() => {
    const subscriptions = [
      on("files-drag", onDrag),
      on("files-dropped", (dropped) => {
        useImports.setState({ drag: null });
        onDrop(dropped);
      }),
    ];
    return () => subscriptions.forEach((unsubscribe) => unsubscribe());
  }, []);
}
