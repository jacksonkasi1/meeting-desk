import { screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const groups = () =>
  within(screen.getByRole("main")).getAllByRole("region").map((r) => r.getAttribute("aria-label"));

it("lists meetings under the day they took place", async () => {
  await renderApp();
  await screen.findByRole("button", { name: "Vendor onboarding review" });
  expect(groups().slice(0, 2)).toEqual(["Today", "Yesterday"]);
  expect(groups()[2]).toMatch(/^[A-Z][a-z]+day, /);
  expect(new Set(groups()).size).toBe(groups().length);
  expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(/^Meetings$/);
});

it("offers both ways to begin when there are no meetings", async () => {
  await renderApp("empty");
  expect(await screen.findByText("Record your first meeting")).toBeVisible();
  expect(button("Start Recording")).toBeVisible();
  expect(button("Import Audio")).toBeVisible();
  expect(screen.queryByRole("searchbox")).toBeNull();
});

it("searches transcripts once typing stops and shows the matching text", async () => {
  const user = await renderApp();
  await screen.findByRole("button", { name: "Vendor onboarding review" });
  const before = backend.called("list_meetings").length;
  await user.type(screen.getByRole("searchbox"), "retention");
  await waitFor(() => expect(screen.getAllByText("retention")[0]?.tagName).toBe("MARK"));
  expect(screen.queryByRole("button", { name: "Design critique" })).toBeNull();
  // One request, not one for each letter.
  expect(backend.called("list_meetings")).toHaveLength(before + 1);
});

it("explains an empty search and clears the filters", async () => {
  const user = await renderApp();
  await user.type(await screen.findByRole("searchbox"), "zebra");
  expect(await screen.findByText("No meetings match")).toBeVisible();
  await user.click(button("Show all meetings"));
  expect(await screen.findByRole("button", { name: "Design critique" })).toBeVisible();
  expect(screen.getByRole("searchbox")).toHaveValue("");
});

it("filters by status", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "Filter" }));
  await user.click(await screen.findByRole("menuitemradio", { name: "Needs review" }));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Design critique" })).toBeNull());
  expect(button("Vendor onboarding review")).toBeVisible();
});

it("filters by date, says so, and resets", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "Filter" }));
  await user.click(await screen.findByRole("menuitemradio", { name: "Today" }));
  await waitFor(() => expect(groups()).toEqual(["Today"]));
  expect(button("Filter: Today")).toBeVisible();
  await user.click(button("Reset filter"));
  expect(await screen.findByRole("button", { name: "Design critique" })).toBeVisible();
  expect(button("Filter")).toBeVisible();
});

it("shows a status only while a meeting is under way or needs attention", async () => {
  await renderApp();
  const row = async (name: string) =>
    (await screen.findByRole("button", { name })).closest("li") as HTMLElement;
  expect(within(await row("Quarterly risk committee")).getByText("42%")).toBeVisible();
  expect(await row("Vendor onboarding review")).toHaveTextContent("Needs review");
  expect(await row("Weekly operations sync")).not.toHaveTextContent("Ready");
  expect(await row("Incident review")).not.toHaveTextContent("Reviewed");
});

it("enables only the actions that apply to a meeting", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: /More actions for Customer/ }));
  expect(await screen.findByRole("menuitem", { name: /Try transcribing again/ })).toBeVisible();
  await user.keyboard("{Escape}");
  await user.click(await screen.findByRole("button", { name: /More actions for Quarterly/ }));
  const menu = await screen.findByRole("menu");
  expect(within(menu).queryByRole("menuitem", { name: /Try transcribing again/ })).toBeNull();
  expect(within(menu).getByRole("menuitem", { name: /Delete/ })).not.toHaveAttribute("aria-disabled");
  expect(within(menu).getByRole("menuitem", { name: /Rename/ })).not.toHaveAttribute("aria-disabled");
});

it("deletes only after confirmation and keeps the dialog open on failure", async () => {
  const user = await renderApp();
  const remove = async () => {
    await user.click(await screen.findByRole("button", { name: /More actions for Incident/ }));
    await user.click(await screen.findByRole("menuitem", { name: /Delete/ }));
  };
  await remove();
  await user.click(button("Cancel"));
  expect(backend.called("delete_meeting")).toHaveLength(0);

  await remove();
  backend.failNext("delete_meeting", { code: "storage_unavailable", message: "The disk is missing.", action: "Reconnect it." });
  await user.click(button("Delete"));
  expect(await screen.findByRole("alert")).toHaveTextContent("The disk is missing. Reconnect it.");
  await user.click(button("Delete"));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Incident review" })).toBeNull());
});

it("renames a meeting", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: /More actions for Incident/ }));
  await user.click(await screen.findByRole("menuitem", { name: /Rename/ }));
  await user.clear(await screen.findByLabelText("Title"));
  await user.type(screen.getByLabelText("Title"), "Outage review{Enter}");
  expect(await screen.findByRole("button", { name: "Outage review" })).toBeVisible();
});

it("imports the chosen files with one language, and retries only what failed", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "Import Audio" }));
  expect(await screen.findByText("site-visit.m4a")).toBeVisible();
  backend.failNext("import_audio", { code: "audio_corrupted", message: "The file can't be read.", action: null });
  await user.click(button("Import 2 files"));
  expect(await screen.findByRole("alert")).toHaveTextContent("site-visit.m4a: The file can't be read.");
  await user.click(button("Try again"));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(backend.called("import_audio").map((a) => String(a.path).split("/").pop())).toEqual([
    "site-visit.m4a",
    "follow-up.wav",
    "site-visit.m4a",
  ]);
});
