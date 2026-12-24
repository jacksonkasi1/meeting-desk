import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { askAbout, expandAssistant, openAssistantWith, useAssistant } from "@/stores/assistant";
import { useAssistantFocus } from "@/stores/assistant-focus";
import { go } from "@/stores/nav";
import { answered, button, chip, field, openEarlier, openPanel, pane } from "./assistant-helpers";
import { backend } from "./mock/backend";
import { renderApp } from "./render-app";

const lastAsk = () => backend.called("ask_assistant").at(-1)?.ask;
const suggestions = () => within(screen.getByRole("list", { name: "Suggestions" })).getAllByRole("button").map((b) => b.textContent);
const words = { text: "The fourth vendor asked", segmentIds: [] };

it("suggests what fits, and asks it with one click", async () => {
  const user = await openPanel("assistant-empty");
  expect(suggestions()).toContain("Draft a follow-up email");
  act(() => go({ name: "meetings" }));
  expect(suggestions()).toContain("Make a folder for each project");
  await user.click(button("Give every meeting a clear title"));
  expect(lastAsk()).toMatchObject({ text: "Give every meeting a clear title", scope: { kind: "all" }, focus: null });
});

it("asks about chosen meetings or a folder", async () => {
  const user = await openPanel("assistant-empty");
  await user.click(chip());
  const search = await screen.findByRole("searchbox", { name: "Find a meeting or folder" });
  await user.type(search, "incident");
  await user.click(await screen.findByRole("checkbox", { name: "Incident review" }));
  await user.clear(search);
  await user.click(screen.getByRole("checkbox", { name: "Weekly operations sync" }));
  await user.keyboard("{Escape}");
  expect(chip()).toHaveTextContent("3 meetings");
  await user.click(chip());
  await user.click(await within(await screen.findByRole("dialog")).findByRole("button", { name: "Risk committee" }));
  expect(chip()).toHaveTextContent("Folder: Risk committee");
  await user.type(field(), "Compare them{Enter}");
  expect(lastAsk().scope).toEqual({ kind: "folder", id: "f-risk" });
});

it("never changes the meetings of a running conversation by itself", async () => {
  const user = await openPanel("assistant-empty");
  await user.type(field(), "What was decided?{Enter}");
  await answered();
  act(() => go({ name: "transcript", id: "m-done" }));
  await waitFor(() => expect(useAssistantFocus.getState().focus?.meetingId).toBe("m-done"));
  expect(chip()).toHaveTextContent("Vendor onboarding review");
  await user.type(field(), "And then?{Enter}");
  // "This" would be a meeting the question may not reach.
  expect(lastAsk()).toMatchObject({ scope: { kind: "meetings", ids: ["m-review"] }, focus: null });
  await answered();
  await user.click(button("New conversation"));
  expect(chip()).toHaveTextContent("This meeting");
});

it("starts a new conversation on the full page about all meetings", async () => {
  const user = await openPanel("assistant-empty");
  await user.type(field(), "What was decided?{Enter}");
  await answered();
  act(() => expandAssistant());
  expect(chip()).not.toHaveTextContent("All meetings");
  await user.click(button("New conversation"));
  expect(chip()).toHaveTextContent("All meetings");
});

it("turns to a new recording by itself", async () => {
  const user = await openPanel("assistant-empty");
  await user.type(field(), "What was decided?{Enter}");
  await answered();
  await user.keyboard("{Meta>}n{/Meta}");
  await waitFor(() => expect(useAssistant.getState().conversation).toBeNull());
  expect(chip()).toHaveTextContent("This meeting");
});

it("asks about a selection, which can be left out", async () => {
  const user = await openPanel("assistant-empty");
  act(() => askAbout(words));
  expect(field()).toHaveFocus();
  expect(suggestions()).toContain("Explain this");
  await user.click(button("Leave out the selected text"));
  expect(suggestions()).not.toContain("Explain this");
  act(() => askAbout(words));
  await user.type(field(), "Why?{Enter}");
  expect(lastAsk().focus).toMatchObject({ meetingId: "m-review", selection: words });
  expect(await pane().findByText(words.text)).toBeVisible();
  expect(useAssistant.getState().quote).toBeNull();
});

it("starts another conversation for a selection of another meeting", async () => {
  const user = await openPanel();
  await openEarlier(user, "What was decided?");
  act(() => askAbout(words, "m-done"));
  expect(screen.queryByRole("group", { name: "Conversation" })).toBeNull();
  await user.type(field(), "Why?{Enter}");
  expect(lastAsk()).toMatchObject({ conversationId: null, focus: { meetingId: "m-done" } });
});

it("follows what is selected beside it until a person turns to it", async () => {
  const user = await openPanel("assistant-empty");
  const { select } = useAssistantFocus.getState();
  act(() => select(words));
  expect(useAssistant.getState().quote?.selection).toEqual(words);
  act(() => select(null));
  expect(useAssistant.getState().quote).toBeNull();
  act(() => select(words));
  await user.click(field());
  act(() => select(null));
  expect(useAssistant.getState().quote?.selection).toEqual(words);
});

it("can be opened for some meetings", async () => {
  await renderApp("assistant");
  await screen.findByRole("button", { name: "Incident review" });
  act(() => openAssistantWith(["m-done", "m-ready"]));
  expect(chip()).toHaveTextContent("2 meetings");
});

it("offers to ask where text is selected, without taking the selection", async () => {
  const user = await renderApp("assistant");
  await user.click(await screen.findByRole("button", { name: "Vendor onboarding review" }));
  // The summary and the notes have a toolbar of their own.
  await user.click(await screen.findByRole("tab", { name: "Transcript" }));
  const line = (await screen.findAllByText(/We can, but only for the first two/))[0] as Element;
  Range.prototype.getBoundingClientRect = () => new DOMRect(300, 300, 100, 20);
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
  const choose = (element: Element) => {
    fireEvent.pointerDown(element);
    document.getSelection()?.selectAllChildren(element);
    fireEvent.pointerUp(element);
  };
  choose(line);
  const pop = within(await screen.findByRole("toolbar", { name: "Ask about the selection" }));
  await user.click(pop.getByRole("button", { name: "Translate" }));
  expect(field()).toHaveValue("Translate this into ");
  expect(useAssistant.getState().quote).toMatchObject({ part: "transcript", selection: { text: line.textContent } });
  expect(screen.queryByRole("toolbar", { name: "Ask about the selection" })).toBeNull();
  // Text that belongs to no meeting is left alone.
  choose(screen.getByRole("heading", { level: 1 }));
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(screen.queryByRole("toolbar", { name: "Ask about the selection" })).toBeNull();
});

it("knows which passages were selected", async () => {
  const user = await renderApp("assistant");
  await user.click(await screen.findByRole("button", { name: "Vendor onboarding review" }));
  await user.click(await screen.findByRole("tab", { name: "Transcript" }));
  const [first] = await screen.findAllByText(/We can, but only for the first two/);
  fireEvent.pointerDown(first as Element);
  document.getSelection()?.selectAllChildren(first as Element);
  fireEvent.pointerUp(first as Element);
  await screen.findByRole("toolbar", { name: "Ask about the selection" });
  // What was said is not reworded.
  expect(screen.queryByRole("button", { name: "Improve" })).toBeNull();
  await user.click(button("Explain"));
  expect(lastAsk()).toMatchObject({ text: "Explain this", focus: { part: "transcript", selection: { segmentIds: ["m-review-g4"] } } });
});

it("takes the first meeting found with Return", async () => {
  const user = await openPanel("assistant-empty");
  await user.click(chip());
  await user.type(await screen.findByRole("searchbox", { name: "Find a meeting or folder" }), "weekly{Enter}");
  expect(chip()).toHaveTextContent("Weekly operations sync");
  expect(screen.queryByRole("searchbox", { name: "Find a meeting or folder" })).toBeNull();
});

it("suggests nothing to ask before there is a meeting", async () => {
  const user = await renderApp("empty");
  await user.click(button("Ask"));
  expect(await screen.findByText("Record or import a meeting first.")).toBeVisible();
  expect(screen.queryByRole("list", { name: "Suggestions" })).toBeNull();
});
