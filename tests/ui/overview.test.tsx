import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

const panel = () => within(screen.getByRole("complementary", { name: "Overview" }));

/** The preview is there for those who want it. */
async function withPreview(scenario?: Scenario) {
  const user = await renderApp(scenario);
  await user.click(await screen.findByRole("button", { name: "Show preview" }));
  return user;
}

it("shows the newest meeting first, then the one pointed at, and keeps it", async () => {
  const user = await withPreview();
  expect(await panel().findByRole("heading", { name: "Vendor onboarding review" })).toBeInTheDocument();
  await user.hover(await screen.findByRole("button", { name: "Weekly operations sync" }));
  expect(await panel().findByRole("heading", { name: "Weekly operations sync" })).toBeInTheDocument();
  await user.hover(screen.getByRole("searchbox"));
  await act(async () => new Promise((resolve) => setTimeout(resolve, 200)));
  expect(panel().getByRole("heading", { name: "Weekly operations sync" })).toBeInTheDocument();
});

it("follows the keyboard, and hides raw recording paths behind Recording details", async () => {
  const user = await withPreview();
  (await screen.findByRole("button", { name: "Vendor onboarding review" })).focus();
  await user.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}");
  expect(await panel().findByRole("heading", { name: "Weekly operations sync" })).toBeInTheDocument();
  expect(await panel().findByRole("list", { name: "Speakers" })).toBeInTheDocument();
  expect(panel().queryByText(/audio\/m-ready$/)).toBeNull();
  await user.click(panel().getByRole("button", { name: "Recording details" }));
  expect(await panel().findByText(/audio\/m-ready$/)).toBeInTheDocument();
  expect(panel().getByText(/Encrypted · 52 MB/)).toBeInTheDocument();
  await user.click(panel().getByRole("button", { name: "Show in Finder" }));
  expect(backend.called("reveal_meeting_audio")).toEqual([{ id: "m-ready" }]);
});

it("says so when the audio was deleted, and offers no way to it", async () => {
  const user = await withPreview();
  await user.hover(await screen.findByRole("button", { name: "Incident review" }));
  expect(await panel().findByRole("heading", { name: "Incident review" })).toBeInTheDocument();
  await user.click(await panel().findByRole("button", { name: "Recording details" }));
  expect(await panel().findByText("The audio was deleted.")).toBeInTheDocument();
  expect(panel().queryByRole("button", { name: "Show in Finder" })).toBeNull();
});

it("has the same details in the menu, for a narrow window", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "More actions for Weekly operations sync" }));
  await user.click(await screen.findByRole("menuitem", { name: "Details" }));
  const dialog = within(await screen.findByRole("dialog", { name: "Weekly operations sync" }));
  await user.click(await dialog.findByRole("button", { name: "Recording details" }));
  expect(await dialog.findByRole("button", { name: "Show in Finder" })).toBeVisible();
  await user.click(button("Close"));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
});

it("shows how the summary begins, and the first words where there is none", async () => {
  const user = await withPreview("summary");
  expect(await panel().findByRole("heading", { name: "Summary" })).toBeVisible();
  await user.hover(await screen.findByRole("button", { name: "Weekly operations sync" }));
  expect(await panel().findByRole("heading", { name: "First words" })).toBeVisible();
});
