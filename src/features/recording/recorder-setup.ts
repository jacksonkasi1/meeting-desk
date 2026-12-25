import { create } from "zustand";

/** Whether "Microphone and language" is open at the control in the top bar. A warning on the recording screen opens it too. */
export const useRecorderSetup = create<{ open: boolean }>(() => ({ open: false }));

export const showRecorderSetup = (open = true) => useRecorderSetup.setState({ open });
