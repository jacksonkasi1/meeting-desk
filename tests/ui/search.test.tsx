import { screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { renderApp } from "./render-app";

const results = () => within(screen.getByRole("listbox", { name: "Results" }));

async function search(words: string) {
  const user = await renderApp();
  await user.keyboard("{Meta>}k{/Meta}");
  await user.type(await screen.findByRole("combobox", { name: /Search meetings/ }), words);
  return user;
}

it("finds a meeting and opens it with the keyboard", async () => {
  const user = await search("incident");
  expect(await results().findByRole("option", { name: /Incident review/, selected: true })).toBeVisible();
  await waitFor(() => expect(results().getAllByRole("option")).toHaveLength(1));
  await user.keyboard("{Enter}");
  expect(await screen.findByRole("tab", { name: "Transcript" })).toBeVisible();
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("finds folders and actions by name", async () => {
  const user = await search("hiring");
  expect(await results().findByRole("option", { name: "Hiring" })).toBeVisible();
  await user.clear(screen.getByRole("combobox"));
  await user.type(screen.getByRole("combobox"), "ai models");
  await user.click(await results().findByRole("option", { name: "AI Models" }));
  expect(await screen.findByRole("heading", { name: "AI Models", level: 1 })).toBeVisible();
});

it("says so when nothing fits", async () => {
  await search("zzzz");
  expect(await screen.findByText("Nothing found. Try another word.")).toBeVisible();
});

it("goes back to the page before, and forward again", async () => {
  const user = await renderApp();
  expect(screen.getByRole("button", { name: "Back" })).toBeDisabled();
  await user.click(screen.getByRole("button", { name: "AI Models" }));
  await user.click(screen.getByRole("button", { name: "Back" }));
  expect(await screen.findByRole("heading", { name: "Meetings", level: 1 })).toBeVisible();
  await user.click(screen.getByRole("button", { name: "Forward" }));
  expect(await screen.findByRole("heading", { name: "AI Models", level: 1 })).toBeVisible();
});
