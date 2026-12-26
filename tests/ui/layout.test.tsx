import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { useLayout } from "@/stores/layout";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";
import { system } from "./setup";

const sidebar = () => within(screen.getByRole("navigation", { name: "Main" }));

it("shrinks the sidebar to icons that still lead everywhere, and remembers it", async () => {
  const user = await renderApp("recording");
  await screen.findByRole("button", { name: /Board preparation/ });
  await user.click(button("Hide sidebar"));
  expect(screen.queryByText("Meeting Desk")).toBeNull();
  expect(sidebar().getByRole("button", { name: "Meetings" })).toHaveAttribute("aria-current", "page");
  expect(screen.getByRole("button", { name: /Board preparation/ })).toBeVisible();
  expect(sidebar().getByRole("button", { name: /^Transcribing/ })).toBeVisible();
  await user.click(sidebar().getByRole("button", { name: "AI Models" }));
  expect(await screen.findByRole("heading", { name: "AI Models" })).toBeVisible();
  expect(localStorage.getItem("sidebar-collapsed")).toBe("true");
  await user.keyboard("{Meta>}b{/Meta}");
  expect(screen.getByText("Meeting Desk")).toBeVisible();
  expect(useLayout.getState().collapsed).toBe(false);
});

it("keeps the sidebar button and the ways back in one row beside the buttons of the window", async () => {
  const user = await renderApp();
  const start = button("Hide sidebar").parentElement;
  const row = [...(start?.children ?? [])].map((child) => child.getAttribute("aria-label"));
  expect(row).toEqual(["Hide sidebar", "Back", "Forward"]);
  expect(start).toHaveClass("pl-lights", "w-sidebar");
  // With the icons alone the three stay where they are.
  await user.click(button("Hide sidebar"));
  expect(button("Show sidebar").parentElement).toBe(start);
  expect(start).toHaveClass("pl-lights", "w-bar-start");
  // A window that fills the screen has no buttons of its own, and their room is used.
  act(() => backend.emit("window-full-screen", true));
  expect(start).toHaveClass("pl-2");
  expect(start).not.toHaveClass("pl-lights");
  await user.click(button("Show sidebar"));
  expect(start).toHaveClass("pl-3.5");
  act(() => backend.emit("window-full-screen", false));
  expect(start).toHaveClass("pl-lights");
});

it("asks whether the window fills the screen when it opens", async () => {
  await renderApp("default", () => (backend.state.fullScreen = true));
  await waitFor(() => expect(button("Hide sidebar").parentElement).toHaveClass("pl-3.5"));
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
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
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
