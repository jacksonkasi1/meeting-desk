import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { openAssistant } from "@/stores/assistant";
import { useAssistant } from "@/stores/assistant-state";
import { backend } from "./mock/backend";
import { setSummary } from "./mock/commands-summary";
import { makeSummary } from "./mock/summaries";
import { button, choose, editor, openNotes, TITLE } from "./notes-editor";
import { renderApp } from "./render-app";

const tools = () => within(screen.getByRole("group", { name: "Text tools" }));
const bar = () => screen.queryByRole("region", { name: "Transforms" });
const field = () => screen.getByRole("textbox", { name: "Follow up or ask a question" });
const history = () => screen.queryByRole("complementary", { name: "Earlier summaries" });

async function openAi() {
  const user = await openNotes("notes");
  await user.click(tools().getByRole("button", { name: "Transforms" }));
  return user;
}

/** With two earlier ones. */
async function openHistory() {
  const user = await renderApp("summary");
  await user.click(await screen.findByRole("button", { name: TITLE }));
  await screen.findByRole("textbox", { name: "Summary" });
  for (const overview of ["The second one.", "The third one."]) {
    await act(async () => setSummary(backend.state, "m-review", { summary: makeSummary({ overview }) }));
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Summary" })).toHaveTextContent(overview));
  }
  await user.click(await tools().findByRole("button", { name: "Earlier summaries" }));
  return user;
}

it("takes the place of the small buttons, and the keyboard", async () => {
  await openAi();
  expect(bar()).toBeVisible();
  expect(field()).toHaveFocus();
  expect(screen.queryByRole("group", { name: "Text tools" })).toBeNull();
});

it("closes with Escape and gives the keyboard back to its button", async () => {
  const user = await openAi();
  await user.keyboard("{Escape}");
  expect(bar()).toBeNull();
  const opener = tools().getByRole("button", { name: "Transforms" });
  expect(opener).toHaveFocus();
  expect(opener).toHaveAttribute("aria-expanded", "false");
  // What slid away is not left in the page.
  await waitFor(() => expect(document.querySelector("[data-dock]")).toBeNull());
});

it("closes with its button", async () => {
  const user = await openAi();
  await user.click(within(bar() as HTMLElement).getByRole("button", { name: "Close" }));
  expect(bar()).toBeNull();
  expect(tools().getByRole("button", { name: "Transforms" })).toHaveFocus();
});

it("leaves the keyboard to who is writing when Escape closes it", async () => {
  const user = await openAi();
  await act(async () => editor().view.dom.focus());
  await user.keyboard("{Escape}");
  expect(bar()).toBeNull();
  expect(editor().isFocused).toBe(true);
});

it("goes on showing what is meant while a question is typed", async () => {
  const user = await openAi();
  await choose("Ask Karthik about the");
  await user.click(field());
  expect(document.querySelector(".note-held")).toHaveTextContent("Ask Karthik about the");
  await user.keyboard("Why?{Enter}");
  await waitFor(() => expect(backend.called("ask_assistant")).toHaveLength(1));
  expect(backend.called("ask_assistant")[0]).toMatchObject({ ask: { text: "Why?", focus: { selection: { text: "Ask Karthik about the" } } } });
});

it("comes back after a decision, with a way to undo it", async () => {
  const user = await openAi();
  await user.click(button("Polish"));
  await user.click(await screen.findByRole("button", { name: "Apply" }));
  expect(await screen.findByRole("button", { name: "Undo" })).toBeVisible();
  expect(bar()).toBeVisible();
  // One button closes it all.
  expect(screen.getAllByRole("button", { name: "Close" })).toHaveLength(1);
});

const panel = () => within(history() as HTMLElement);
const earlier = () => screen.queryByRole("region", { name: /^Summary from / });
const present = () => screen.queryByRole("textbox", { name: "Summary" });

/** Reads the one with these first words. */
async function read(user: Awaited<ReturnType<typeof openHistory>>, words: RegExp) {
  await user.click(panel().getByRole("button", { name: words }));
  await waitFor(() => expect(earlier()).toHaveTextContent(words.source.slice(1)));
}

it("shows an earlier summary in place of the text, and changes nothing by that", async () => {
  const user = await openHistory();
  expect(history()).toHaveFocus();
  expect(panel().getAllByRole("listitem")).toHaveLength(2);
  await read(user, /^The team went through/);
  expect(panel().getByRole("button", { name: /^The team went through/ })).toHaveAttribute("aria-current", "true");
  // What it would bring back, and what would go.
  expect(document.querySelector(".note-proposed")).toHaveTextContent("The team went through");
  expect(document.querySelector(".note-old")).toHaveTextContent("The third one.");
  expect(present()).toBeNull();
  expect(screen.queryByRole("group", { name: "Text tools" })).toBeNull();
  await user.click(earlier() as HTMLElement);
  await user.keyboard("Typed");
  await read(user, /^The second one/);
  await user.click(screen.getByRole("button", { name: "Back to the present text" }));
  expect(earlier()).toBeNull();
  expect(present()).toHaveTextContent("The third one.");
  expect(present()).not.toHaveTextContent("Typed");
  expect(history()).toHaveFocus();
  expect(backend.called("save_summary_document")).toHaveLength(0);
  expect(backend.called("restore_summary_version")).toHaveLength(0);
});

it("brings an earlier summary back, and keeps the one that was there", async () => {
  const user = await openHistory();
  await read(user, /^The team went through/);
  await user.click(screen.getByRole("button", { name: "Bring back" }));
  await waitFor(() => expect(present()).toHaveTextContent("The team went through"));
  expect(earlier()).toBeNull();
  expect(await panel().findByRole("button", { name: /^The third one/ })).toBeVisible();
  expect(panel().getAllByRole("listitem")).toHaveLength(2);
});

it("returns to the text with Escape, wherever the keyboard is", async () => {
  const user = await openHistory();
  await read(user, /^The second one/);
  await user.click(earlier() as HTMLElement);
  await user.keyboard("{Escape}");
  expect(earlier()).toBeNull();
  expect(history()).toBeNull();
  expect(present()).toHaveTextContent("The third one.");
  expect(tools().getByRole("button", { name: "Earlier summaries" })).toHaveFocus();
});

it("returns to the text when the Assistant or another part is opened", async () => {
  const user = await openHistory();
  await read(user, /^The second one/);
  act(() => openAssistant());
  await waitFor(() => expect(earlier()).toBeNull());
  expect(present()).toBeVisible();
  await user.click(tools().getByRole("button", { name: "Earlier summaries" }));
  await read(user, /^The second one/);
  await user.click(screen.getByRole("tab", { name: "Transcript" }));
  await user.click(screen.getByRole("tab", { name: "Summary" }));
  expect(await screen.findByRole("textbox", { name: "Summary" })).toHaveTextContent("The third one.");
  expect(earlier()).toBeNull();
});

it("says when an earlier summary cannot be read, and leaves the text", async () => {
  const user = await openHistory();
  backend.failNext("summary_version", { code: "not_found", message: "This is gone.", action: null });
  await user.click(panel().getByRole("button", { name: /^The second one/ }));
  expect(await screen.findByText(/This is gone/)).toBeVisible();
  expect(present()).toBeVisible();
});

it("closes the history with Escape and with its button", async () => {
  const user = await openHistory();
  await user.keyboard("{Escape}");
  expect(history()).toBeNull();
  const opener = tools().getByRole("button", { name: "Earlier summaries" });
  expect(opener).toHaveFocus();
  await user.click(opener);
  await user.click(within(history() as HTMLElement).getByRole("button", { name: "Close" }));
  expect(history()).toBeNull();
  await waitFor(() => expect(document.querySelector('[aria-label="Width of the list"]')).toBeNull());
});

it("shows one panel at a time", async () => {
  const user = await openHistory();
  act(() => openAssistant());
  expect(await screen.findByRole("complementary", { name: "Assistant" })).toBeVisible();
  expect(history()).toBeNull();
  await user.click(tools().getByRole("button", { name: "Earlier summaries" }));
  expect(history()).toBeVisible();
  expect(useAssistant.getState().open).toBe(false);
  expect(screen.queryByRole("complementary", { name: "Assistant" })).toBeNull();
});

it("puts the history away when another part of the meeting is opened", async () => {
  const user = await openHistory();
  await user.click(screen.getByRole("tab", { name: "Transcript" }));
  await waitFor(() => expect(history()).toBeNull());
  await user.click(screen.getByRole("tab", { name: "Summary" }));
  await screen.findByRole("textbox", { name: "Summary" });
  expect(history()).toBeNull();
});
