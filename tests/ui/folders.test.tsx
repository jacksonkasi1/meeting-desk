import { screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const sidebar = () => within(screen.getByRole("navigation", { name: "Main" }));
const folder = (name: string) => sidebar().findByRole("button", { name });

it("lists folders in the sidebar, and opens one", async () => {
  const user = await renderApp();
  expect(await folder("Risk committee")).toHaveTextContent("1");
  await user.click(await folder("Risk committee"));
  expect(await screen.findByRole("heading", { name: "Risk committee", level: 1 })).toBeVisible();
  expect(await screen.findByRole("button", { name: "Vendor onboarding review" })).toBeVisible();
  await waitFor(() => expect(screen.queryByRole("button", { name: "Design critique" })).toBeNull());
  await user.click(await folder("Hiring"));
  expect(await screen.findByText("This folder is empty")).toBeVisible();
  await user.click(await folder("Meetings"));
  expect(await screen.findByRole("button", { name: "Design critique" })).toBeVisible();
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
  const user = await renderApp();
  await user.click(await folder("Risk committee"));
  await user.click(await screen.findByRole("button", { name: "More actions for folder Risk committee" }));
  await user.click(await screen.findByRole("menuitem", { name: /Rename/ }));
  await user.clear(await screen.findByLabelText("Folder name"));
  await user.type(screen.getByLabelText("Folder name"), "Risk 2026{Enter}");
  expect(await folder("Risk 2026")).toBeVisible();
  await user.click(await screen.findByRole("button", { name: "More actions for folder Risk 2026" }));
  await user.click(await screen.findByRole("menuitem", { name: /Delete/ }));
  expect(screen.getByRole("alertdialog")).toHaveTextContent("Its meetings are kept.");
  await user.click(button("Delete Folder"));
  await waitFor(() => expect(screen.queryAllByText("Risk 2026")).toHaveLength(0));
  expect(await screen.findByRole("heading", { name: "Meetings", level: 1 })).toBeVisible();
  expect(await screen.findByRole("button", { name: "Vendor onboarding review" })).toBeVisible();
});

it("renames a folder where it stands in the sidebar", async () => {
  const user = await renderApp();
  (await folder("Hiring")).focus();
  await user.keyboard("{F2}");
  await user.clear(await screen.findByLabelText("Folder name"));
  await user.type(screen.getByLabelText("Folder name"), "People{Enter}");
  expect(await folder("People")).toBeVisible();
});

it("gives a folder a picture and a colour", async () => {
  const user = await renderApp();
  await user.click(await folder("Hiring"));
  await user.click(await screen.findByRole("button", { name: "More actions for folder Hiring" }));
  await user.click(await screen.findByRole("menuitem", { name: "Icon and Color…" }));
  await user.click(await screen.findByRole("button", { name: "Rocket" }));
  await waitFor(() => expect(button("Rocket")).toHaveAttribute("aria-pressed", "true"));
  await user.click(button("Pink"));
  await waitFor(() => expect(backend.state.folders.find((f) => f.name === "Hiring")).toMatchObject({ icon: "rocket", color: "pink" }));
});

it("searches inside an open folder", async () => {
  const user = await renderApp();
  await user.click(await folder("Risk committee"));
  await user.type(screen.getByRole("searchbox"), "design");
  expect(await screen.findByText("No meetings match")).toBeVisible();
});

it("makes a folder from the sidebar", async () => {
  const user = await renderApp("default", () => void (backend.state.folders.length = 0));
  await user.click(await folder("New Folder"));
  await user.type(await screen.findByLabelText("Name"), "Board{Enter}");
  expect(await folder("Board")).toBeVisible();
});
