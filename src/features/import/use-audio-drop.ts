import { useEffect } from "react";
import { on } from "@/services/api";
import { useImports } from "@/stores/imports";
import { receive } from "./receive";

/** Adds the audio files dropped on the window. */
export function useAudioDrop(): void {
  useEffect(() => {
    const subscriptions = [
      on("audio-drag", (over) => useImports.setState({ over })),
      on("audio-dropped", (paths) => {
        useImports.setState({ over: false });
        receive(paths);
      }),
    ];
    return () => subscriptions.forEach((unsubscribe) => unsubscribe());
  }, []);
}
