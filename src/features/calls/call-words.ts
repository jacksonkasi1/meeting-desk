import type { CallNotice } from "@/types";

interface CallWords {
  title: string;
  text: string;
  yes: string;
  no: string;
}

/** The same in the main window and on the floating control. */
export function callWords({ question, app, stopsSoon }: CallNotice): CallWords {
  if (question === "record") {
    // Which app it is, is all that is known.
    return { title: "Record this call?", text: `${app} is using the microphone.`, yes: "Record", no: "Not Now" };
  }
  const ended = `The ${app} call has ended.`;
  return {
    title: "Stop recording?",
    text: stopsSoon ? `${ended} Recording stops in a few seconds.` : ended,
    yes: "Stop",
    no: "Keep Recording",
  };
}
