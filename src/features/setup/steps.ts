import type { SetupStep } from "@/stores/setup";

/** What each step is called in the list at the top. */
export const STEP_NAME: Record<SetupStep, string> = {
  welcome: "Welcome",
  permissions: "Permissions",
  words: "Your words",
  assistant: "Assistant",
  try: "Try it",
  done: "Done",
};
