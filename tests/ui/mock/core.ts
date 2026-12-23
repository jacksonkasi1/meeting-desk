// Stands in for @tauri-apps/api/core in mock mode and in tests.
import { backend } from "./backend";

/** The bundle check looks for this text in production builds. */
export const MOCK_MARKER = "meeting-desk-mock-backend";

export async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  return structuredClone(await backend.invoke(command, args)) as T;
}
