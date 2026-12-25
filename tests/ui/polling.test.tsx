import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { usePolling } from "@/hooks/use-polling";

let hidden = false;
function show(shown: boolean): void {
  hidden = !shown;
  document.dispatchEvent(new Event("visibilitychange"));
}

beforeEach(() => {
  vi.useFakeTimers();
  hidden = false;
  Object.defineProperty(document, "hidden", { configurable: true, get: () => hidden });
});
afterEach(() => {
  vi.useRealTimers();
  Reflect.deleteProperty(document, "hidden");
});

it("asks every few seconds, but not while the window cannot be seen", () => {
  const refresh = vi.fn(async () => undefined);
  const { unmount } = renderHook(() => usePolling(refresh));
  vi.advanceTimersByTime(0);
  expect(refresh).toHaveBeenCalledTimes(1);
  vi.advanceTimersByTime(9000);
  expect(refresh).toHaveBeenCalledTimes(4);

  show(false);
  vi.advanceTimersByTime(60_000);
  expect(refresh).toHaveBeenCalledTimes(4);

  // Shown again: at once, and then as before.
  show(true);
  expect(refresh).toHaveBeenCalledTimes(5);
  vi.advanceTimersByTime(3000);
  expect(refresh).toHaveBeenCalledTimes(6);

  unmount();
  show(true);
  vi.advanceTimersByTime(30_000);
  expect(refresh).toHaveBeenCalledTimes(6);
});
