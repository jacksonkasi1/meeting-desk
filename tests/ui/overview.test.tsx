import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const panel = () => within(screen.getByRole("complementary", { name: "Overview" }));

it("shows the newest meeting first, then the one pointed at, and keeps it", async () => {
  const user = await renderApp();
  expect(await panel().findByRole("heading", { name: "Vendor onboarding review" })).toBeInTheDocument();
  await user.hover(await screen.findByRole("button", { name: "Weekly operations sync" }));
  expect(await panel().findByRole("heading", { name: "Weekly operations sync" })).toBeInTheDocument();
  await user.hover(screen.getByRole("searchbox"));
  await act(async () => new Promise((resolve) => setTimeout(resolve, 200)));
  expect(panel().getByRole("heading", { name: "Weekly operations sync" })).toBeInTheDocument();
});

it("follows the keyboard, and says where the recording is", async () => {
  const user = await renderApp();
  (await screen.findByRole("button", { name: "Vendor onboarding review" })).focus();
  await user.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}");
  expect(await panel().findByText(/audio\/m-ready$/)).toBeInTheDocument();
  expect(panel().getByText(/Encrypted\. It can only be opened in Meeting Desk\./)).toBeInTheDocument();
  expect(panel().getByText("How it begins")).toBeInTheDocument();
  await user.click(panel().getByRole("button", { name: "Show in Finder" }));
  expect(backend.called("reveal_meeting_audio")).toEqual([{ id: "m-ready" }]);
});

it("says so when the audio was deleted, and offers no way to it", async () => {
  const user = await renderApp();
  await user.hover(await screen.findByRole("button", { name: "Incident review" }));
  expect(await panel().findByText("The audio was deleted.")).toBeInTheDocument();
  expect(panel().queryByRole("button", { name: "Show in Finder" })).toBeNull();
});

it("has the same details in the menu, for a narrow window", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "More actions for Weekly operations sync" }));
  await user.click(await screen.findByRole("menuitem", { name: "Details" }));
  const dialog = within(await screen.findByRole("dialog", { name: "Weekly operations sync" }));
  expect(await dialog.findByRole("button", { name: "Show in Finder" })).toBeVisible();
  await user.click(button("Close"));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
});
