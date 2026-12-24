import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { useLayout } from "@/stores/layout";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";
import { system } from "./setup";

const sidebar = () => within(screen.getByRole("navigation", { name: "Main" }));

it("shrinks the sidebar to icons that still lead everywhere, and remembers it", async () => {
  const user = await renderApp("recording");
  await sidebar().findByRole("button", { name: /Board preparation/ });
  await user.click(button("Hide sidebar"));
  expect(screen.queryByText("Meeting Desk")).toBeNull();
  expect(sidebar().getByRole("button", { name: "Meetings" })).toHaveAttribute("aria-current", "page");
  expect(sidebar().getByRole("button", { name: /Board preparation/ })).toBeVisible();
  expect(sidebar().getByRole("button", { name: /^Transcribing/ })).toBeVisible();
  await user.click(sidebar().getByRole("button", { name: "AI Models" }));
  expect(await screen.findByRole("heading", { name: "AI Models" })).toBeVisible();
  expect(localStorage.getItem("sidebar-collapsed")).toBe("true");
  await user.keyboard("{Meta>}b{/Meta}");
  expect(screen.getByText("Meeting Desk")).toBeVisible();
  expect(useLayout.getState().collapsed).toBe(false);
});

it("switches between light and dark with one click, from what is showing", async () => {
  const user = await renderApp();
  act(() => {
    system.dark = true;
    system.listeners.forEach((listener) => listener());
  });
  await user.click(button("Switch to light"));
  await waitFor(() => expect(document.documentElement).not.toHaveClass("dark"));
  await user.click(await screen.findByRole("button", { name: "Switch to dark" }));
  await waitFor(() => expect(backend.state.settings.appearance).toBe("dark"));
  expect(document.documentElement).toHaveClass("dark");
});

it("makes room for the Assistant in a small window, and Stop Recording stays in reach", async () => {
  vi.stubGlobal("innerWidth", 900);
  const user = await renderApp("recording");
  await user.click(await sidebar().findByRole("button", { name: /Board preparation/ }));
  await user.keyboard("{Meta>}j{/Meta}");
  const panel = await screen.findByRole("complementary", { name: "Assistant" });
  expect(panel).not.toHaveClass("absolute");
  expect(button("Stop Recording")).toBeVisible();
  expect(screen.queryByText("Meeting Desk")).toBeNull();
  expect(localStorage.getItem("sidebar-collapsed")).toBeNull();

  // Asking for the names in the sidebar takes the room back.
  await user.click(button("Show sidebar"));
  expect(screen.getByText("Meeting Desk")).toBeVisible();
  expect(screen.queryByRole("complementary", { name: "Assistant" })).toBeNull();
  vi.stubGlobal("innerWidth", 1024);
});
