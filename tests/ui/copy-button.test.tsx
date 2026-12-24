import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { Brief } from "@/components/ui/brief";
import { CopyButton } from "@/components/ui/copy-button";
import { TooltipProvider } from "@/components/ui/tooltip";
import { BRIEF_MS, notifyDone, useBrief } from "@/stores/brief";
import { useToasts } from "@/stores/toasts";

afterEach(() => {
  vi.useRealTimers();
  useBrief.setState({ brief: null });
});

const show = () =>
  render(
    <TooltipProvider>
      <CopyButton label="Copy answer" text={() => "The words"} />
      <Brief />
    </TooltipProvider>,
  );

it("copies, says so once however often it is pressed, and shows a check", async () => {
  const user = userEvent.setup();
  show();
  const button = screen.getByRole("button", { name: "Copy answer" });
  await user.click(button);
  await user.click(button);
  expect(await screen.findAllByText("Copied")).toHaveLength(1);
  expect(await navigator.clipboard.readText()).toBe("The words");
  expect(button.querySelector(".lucide-check")).not.toBeNull();
});

it("says nothing when copying failed, but reports it", async () => {
  const user = userEvent.setup();
  vi.spyOn(navigator.clipboard, "writeText").mockRejectedValueOnce(new Error("no"));
  show();
  await user.click(screen.getByRole("button", { name: "Copy answer" }));
  expect(useToasts.getState().toasts).toHaveLength(1);
  expect(screen.queryByText("Copied")).toBeNull();
});

it("goes away by itself, counted from the newest", () => {
  vi.useFakeTimers();
  show();
  act(() => notifyDone("Copied"));
  act(() => vi.advanceTimersByTime(BRIEF_MS - 100));
  act(() => notifyDone("Saved"));
  expect(screen.queryByText("Copied")).toBeNull();
  act(() => vi.advanceTimersByTime(BRIEF_MS - 100));
  expect(screen.getByText("Saved").parentElement).toHaveAttribute("aria-live", "polite");
  act(() => vi.advanceTimersByTime(200));
  expect(screen.queryByText("Saved")).toBeNull();
});
