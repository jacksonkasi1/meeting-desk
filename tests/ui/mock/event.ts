// Stands in for @tauri-apps/api/event in mock mode and in tests.
import { bus, type Handler } from "./bus";

export async function listen<T>(event: string, handler: (e: { payload: T }) => void) {
  return bus.listen(event, handler as Handler);
}
