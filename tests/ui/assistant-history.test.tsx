import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { useAssistant } from "@/stores/assistant";
import { button, field, openEarlier, openPanel } from "./assistant-helpers";
import { backend } from "./mock/backend";

const list = () => within(screen.getByRole("navigation", { name: "Conversations" }));

it("finds an earlier conversation by its age or its name", async () => {
  const user = await openPanel();
  await user.click(await screen.findByRole("button", { name: "Conversations" }));
  expect(list().getAllByRole("heading").map((h) => h.textContent)).toEqual(["Today", "Yesterday", "Last 7 days", "Earlier"]);
  await user.type(screen.getByRole("searchbox", { name: "Search conversations" }), "email");
  expect(list().getAllByRole("listitem")).toHaveLength(1);
  await user.click(list().getByRole("button", { name: "Draft a follow-up email" }));
  expect(await screen.findByText(/Thank you for today/)).toBeVisible();
  expect(useAssistant.getState().scope).toEqual({ kind: "meetings", ids: ["m-review"] });
});

it("renames a conversation in its place", async () => {
  const user = await openPanel();
  await user.click(await screen.findByRole("button", { name: "Conversations" }));
  await user.click(await screen.findByRole("button", { name: "Rename Tidy the folders" }));
  await user.keyboard("Other name{Escape}");
  expect(backend.called("rename_conversation")).toHaveLength(0);
  expect(list().getByRole("button", { name: "Tidy the folders" })).toHaveFocus();
  await user.click(button("Rename Tidy the folders"));
  await user.keyboard("Folders in June{Enter}");
  expect(await list().findByRole("button", { name: "Folders in June" })).toBeVisible();
});

it("offers the same with a right-click", async () => {
  const user = await openPanel();
  await user.click(await screen.findByRole("button", { name: "Conversations" }));
  fireEvent.contextMenu(list().getByRole("button", { name: "Tidy the folders" }));
  await user.click(await screen.findByRole("menuitem", { name: "Rename" }));
  const name = await screen.findByRole("textbox", { name: "Name of the conversation" });
  expect(name).toHaveValue("Tidy the folders");
  // The menu gives the keyboard back when it closes, which must not end this.
  await waitFor(() => expect(name).toHaveFocus());
});

it("asks before deleting a conversation", async () => {
  const user = await openPanel();
  await openEarlier(user, "What was decided?");
  await user.click(button("Conversations"));
  await user.click(button("Delete What was decided?"));
  const question = within(await screen.findByRole("alertdialog", { name: "Delete “What was decided?”?" }));
  expect(question.getByRole("button", { name: "Cancel" })).toHaveFocus();
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(button("Delete What was decided?")).toHaveFocus();
  expect(backend.called("delete_conversation")).toHaveLength(0);
  await user.click(button("Delete What was decided?"));
  await user.click(button("Delete Conversation"));
  await waitFor(() => expect(useAssistant.getState().conversation).toBeNull());
  expect(backend.called("delete_conversation")).toEqual([{ id: "c-1" }]);
});

it("shows the list beside the conversation on the whole page, and hides it", async () => {
  const user = await openPanel();
  await user.click(button("Use the full window"));
  await user.click(list().getByRole("button", { name: "What was decided?" }));
  expect(await screen.findByText("Start the contract review")).toBeVisible();
  expect(list().getByRole("button", { name: "What was decided?" })).toHaveAttribute("aria-current", "true");
  await user.click(button("Conversations"));
  expect(screen.queryByRole("navigation", { name: "Conversations" })).toBeNull();
  await user.click(button("New conversation"));
  expect(field()).toHaveFocus();
});
