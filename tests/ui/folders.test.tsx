import { screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const tab = (name: string) => screen.getByRole("tab", { name });
const row = async (name: string) =>
  within((await screen.findByRole("button", { name })).closest("li") as HTMLElement);

async function openFolders() {
  const user = await renderApp();
  await user.click(await screen.findByRole("tab", { name: "Folders" }));
  return user;
}

it("lists folders with how much is in them, and opens one", async () => {
  const user = await openFolders();
  expect((await row("Risk committee")).getByText("1 meeting")).toBeVisible();
  expect((await row("Hiring")).getByText("Empty")).toBeVisible();
  await user.click(button("Risk committee"));
  expect(await screen.findByRole("button", { name: "Vendor onboarding review" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "Design critique" })).toBeNull();
  await user.click(button("All folders"));
  await user.click(button("Hiring"));
  expect(await screen.findByText("This folder is empty")).toBeVisible();
});

it("puts a meeting in a folder and takes it out", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "Add Design critique to a folder" }));
  await user.click(await screen.findByRole("option", { name: "Hiring" }));
  await user.click(await screen.findByRole("button", { name: "Design critique is in Hiring. Change folder" }));
  await user.click(await screen.findByRole("button", { name: "Remove from folder" }));
  expect(await screen.findByRole("button", { name: "Add Design critique to a folder" })).toBeInTheDocument();
  expect(backend.called("set_meeting_folder")).toEqual([
    { meetingId: "m-cancelled", folderId: "f-hiring" },
    { meetingId: "m-cancelled", folderId: null },
  ]);
});

it("makes a folder for a meeting in one step, and refuses a name twice", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "Add Incident review to a folder" }));
  await user.click(await screen.findByRole("button", { name: "Create new folder" }));
  await user.type(await screen.findByLabelText("Name"), "hiring{Enter}");
  expect(await screen.findByRole("alert")).toHaveTextContent("There is already a folder with that name.");
  await user.clear(screen.getByLabelText("Name"));
  await user.type(screen.getByLabelText("Name"), "Outages{Enter}");
  expect(await screen.findByRole("button", { name: "Incident review is in Outages. Change folder" })).toBeVisible();
});

it("renames a folder, and keeps its meetings when it is deleted", async () => {
  const user = await openFolders();
  await user.click(await screen.findByRole("button", { name: "More actions for folder Risk committee" }));
  await user.click(await screen.findByRole("menuitem", { name: /Rename/ }));
  await user.clear(await screen.findByLabelText("Folder name"));
  await user.type(screen.getByLabelText("Folder name"), "Risk 2026{Enter}");
  await user.click(await screen.findByRole("button", { name: "Risk 2026" }));
  await user.click(await screen.findByRole("button", { name: "More actions for folder Risk 2026" }));
  await user.click(await screen.findByRole("menuitem", { name: /Delete/ }));
  expect(screen.getByRole("alertdialog")).toHaveTextContent("Its meetings are kept.");
  await user.click(button("Delete Folder"));
  await waitFor(() => expect(screen.queryByText("Risk 2026")).toBeNull());
  await user.click(tab("All meetings"));
  expect(await screen.findByRole("button", { name: "Vendor onboarding review" })).toBeVisible();
});

it("searches inside an open folder, and everywhere from the list of folders", async () => {
  const user = await openFolders();
  await user.click(await screen.findByRole("button", { name: "Risk committee" }));
  await user.type(screen.getByRole("searchbox"), "design");
  expect(await screen.findByText("No meetings match")).toBeVisible();
  await user.clear(screen.getByRole("searchbox"));
  await user.click(button("All folders"));
  await user.type(screen.getByRole("searchbox"), "design");
  expect(tab("All meetings")).toHaveAttribute("aria-selected", "true");
  expect(await screen.findByRole("button", { name: "Design critique" })).toBeVisible();
});

it("invites to make the first folder", async () => {
  const user = await renderApp("default", () => void (backend.state.folders.length = 0));
  await user.click(await screen.findByRole("tab", { name: "Folders" }));
  await user.click(await screen.findByRole("button", { name: "New Folder" }));
  await user.type(await screen.findByLabelText("Name"), "Board{Enter}");
  expect(await screen.findByRole("button", { name: "Board" })).toBeVisible();
});
