import { screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { useNav } from "@/stores/nav";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const control = () => within(screen.getByRole("group", { name: /^(Recording|Paused|Saving)$/ }));
const sidebar = () => within(screen.getByRole("navigation", { name: "Main" }));

it("offers Record on every page, with the other ways to start behind its arrow", async () => {
  const user = await renderApp();
  await user.click(sidebar().getByRole("button", { name: "Settings" }));
  expect(button("Start Recording")).toBeVisible();
  await user.click(button("More ways to start"));
  expect(await screen.findByRole("menuitem", { name: /^Import Audio…/ })).toBeVisible();
  await user.click(screen.getByRole("menuitem", { name: "Recording Settings…" }));
  expect(useNav.getState().route).toEqual({ name: "settings", tab: "recording" });
});

it("controls the recording from another page, in one place", async () => {
  const user = await renderApp("recording");
  await user.click(sidebar().getByRole("button", { name: "AI Models" }));
  expect(screen.queryByRole("button", { name: "Start Recording" })).toBeNull();
  expect(control().getByRole("timer")).toHaveTextContent(/^12:3\d$/);
  await user.click(control().getByRole("button", { name: "Pause" }));
  expect(await control().findByRole("button", { name: "Resume" })).toBeEnabled();
  expect(useNav.getState().route.name).toBe("models");
  await user.click(control().getByRole("button", { name: "Stop Recording" }));
  await waitFor(() => expect(backend.state.recording).toBeNull());
  // Whoever reads something else stays there, and Record is back.
  expect(useNav.getState().route.name).toBe("models");
  expect(await screen.findByRole("button", { name: "Start Recording" })).toBeVisible();
});

it("lists the microphones behind the arrow, the one in use ticked", async () => {
  const user = await renderApp("recording");
  await user.click(await screen.findByRole("button", { name: "Choose microphone" }));
  const used = await screen.findByRole("menuitemcheckbox", { name: "MacBook Pro Microphone" });
  expect(used).toHaveAttribute("aria-checked", "true");
  await user.click(screen.getByRole("menuitem", { name: "Microphone and language…" }));
  expect(await screen.findByRole("dialog", { name: "Microphone and language" })).toBeVisible();
});

it("folds the folders away under their heading, and remembers it", async () => {
  const user = await renderApp();
  const heading = await sidebar().findByRole("button", { name: "Folders" });
  expect(await sidebar().findByRole("button", { name: /Risk committee/ })).toBeVisible();
  await user.click(heading);
  expect(heading).toHaveAttribute("aria-expanded", "false");
  expect(sidebar().queryByRole("button", { name: /Risk committee/ })).toBeNull();
  expect(sidebar().getByRole("button", { name: "New Folder" })).toBeVisible();
  expect(localStorage.getItem("folders-folded")).toBe("true");
});
