import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { useAssistant } from "@/stores/assistant";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const title = (name: string) => screen.findByRole("button", { name });
const bar = () => within(screen.getByRole("toolbar", { name: "Selected meetings" }));
const openMenu = async (name: string) => {
  fireEvent.contextMenu(await title(name));
  return within(await screen.findByRole("menu"));
};

it("selects with Command and Shift, says how many, and lets go with Escape", async () => {
  const user = await renderApp();
  await user.keyboard("{Meta>}");
  await user.click(await title("Weekly operations sync"));
  await user.keyboard("{/Meta}{Shift>}");
  await user.click(await title("Incident review"));
  await user.keyboard("{/Shift}");
  expect(bar().getByRole("status")).toHaveTextContent("4 selected");
  expect(screen.getByRole("checkbox", { name: "Select Incident review" })).toBeChecked();
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("toolbar", { name: "Selected meetings" })).toBeNull();
});

it("extends the selection with Shift and the arrows, and selects all", async () => {
  const user = await renderApp();
  (await title("Vendor onboarding review")).focus();
  await user.keyboard("{Shift>}{ArrowDown}{ArrowDown}{/Shift}");
  expect(bar().getByRole("status")).toHaveTextContent("3 selected");
  await user.keyboard("{Meta>}a{/Meta}");
  const all = document.querySelectorAll("[data-meeting]").length;
  expect(bar().getByRole("status")).toHaveTextContent(`${all} selected`);
});

it("moves several meetings to a folder at once, and back", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("checkbox", { name: "Select Incident review" }));
  await user.click(screen.getByRole("checkbox", { name: "Select Design critique" }));
  await user.click(bar().getByRole("button", { name: "Move to folder" }));
  await user.click(await screen.findByRole("option", { name: "Hiring" }));
  expect(await screen.findByText("2 meetings moved to Hiring")).toBeVisible();
  const folderOf = (name: string) => backend.state.meetings.find((m) => m.title === name)?.folderId;
  const hiring = backend.state.folders.find((f) => f.name === "Hiring")?.id;
  expect([folderOf("Incident review"), folderOf("Design critique")]).toEqual([hiring, hiring]);
  // The menu is on its way out for a moment.
  await waitFor(() => expect(document.body).not.toHaveStyle({ pointerEvents: "none" }));
  await user.click(button("Undo"));
  await waitFor(() => expect(folderOf("Design critique")).toBeNull());
});

it("deletes the selected meetings after one question", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("checkbox", { name: "Select Incident review" }));
  await user.click(screen.getByRole("checkbox", { name: "Select Design critique" }));
  await user.keyboard("{Backspace}");
  expect(await screen.findByRole("alertdialog")).toHaveTextContent("Delete 2 meetings?");
  await user.click(button("Delete Meetings"));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Design critique" })).toBeNull());
  expect(screen.queryByRole("button", { name: "Incident review" })).toBeNull();
  expect(backend.called("trash_meeting")).toHaveLength(2);
  expect(await screen.findByText("2 meetings moved to the Trash")).toBeVisible();
  await user.click(button("Undo"));
  expect(await screen.findByRole("button", { name: "Incident review" })).toBeVisible();
  expect(await screen.findByRole("button", { name: "Design critique" })).toBeVisible();
});

it("asks the Assistant about the selected meetings", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("checkbox", { name: "Select Incident review" }));
  await user.click(bar().getByRole("button", { name: "Ask Assistant" }));
  await waitFor(() => expect(useAssistant.getState().open).toBe(true));
});

it("has the same menu on a right-click as behind the three dots", async () => {
  const user = await renderApp();
  const names = (menu: ReturnType<typeof within>) =>
    menu.getAllByRole("menuitem").map((item: HTMLElement) => item.textContent);
  const clicked = names(await openMenu("Incident review"));
  await user.keyboard("{Escape}");
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
  await user.click(button("More actions for Incident review"));
  expect(names(within(await screen.findByRole("menu")))).toEqual(clicked);
});

it("renames in place with F2, and Escape leaves the name alone", async () => {
  const user = await renderApp();
  (await title("Incident review")).focus();
  await user.keyboard("{F2}");
  await user.type(await screen.findByRole("textbox", { name: "Meeting title" }), "Changed{Escape}");
  await waitFor(async () => expect(await title("Incident review")).toHaveFocus());
  await user.keyboard("{F2}");
  await user.clear(await screen.findByRole("textbox", { name: "Meeting title" }));
  await user.keyboard("Outage review{Enter}");
  await waitFor(async () => expect(await title("Outage review")).toHaveFocus());
});

it("hides the preview, and remembers it", async () => {
  const user = await renderApp();
  await title("Incident review");
  await user.click(button("Show preview"));
  expect(localStorage.getItem("preview-hidden")).toBe("false");
  await user.click(button("Hide preview"));
  expect(screen.queryByRole("complementary", { name: "Overview" })).toBeNull();
  expect(localStorage.getItem("preview-hidden")).toBe("true");
  await user.click(button("Show preview"));
  expect(screen.getByRole("complementary", { name: "Overview" })).toBeInTheDocument();
});

it("changes the width of the preview from the keyboard", async () => {
  const user = await renderApp();
  await title("Incident review");
  await user.click(button("Show preview"));
  const edge = screen.getByRole("separator", { name: "Width of the preview" });
  const before = Number(edge.getAttribute("aria-valuenow"));
  edge.focus();
  await user.keyboard("{ArrowLeft}");
  expect(Number(edge.getAttribute("aria-valuenow"))).toBeGreaterThan(before);
});

it("offers what can be done with a passage on a right-click", async () => {
  const user = await renderApp();
  await user.click(await title("Vendor onboarding review"));
  await user.click(await screen.findByRole("tab", { name: "Transcript" }));
  const [first] = await within(await screen.findByRole("list", { name: "Transcript" })).findAllByRole("listitem");
  fireEvent.contextMenu(first as HTMLElement);
  const menu = within(await screen.findByRole("menu"));
  for (const name of [/^Edit text/, /^Change speaker/, /^Copy text/, /^Flag for review|^Mark as checked/]) {
    expect(menu.getByRole("menuitem", { name })).toBeVisible();
  }
  await user.click(menu.getByRole("menuitem", { name: /^Edit text/ }));
  expect(await screen.findByRole("textbox", { name: "Edit text" })).toHaveFocus();
});
