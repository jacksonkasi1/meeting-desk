import { screen, waitFor } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const writing = () => backend.state.settings.writing;
const toggle = (name: string) => screen.getByRole("switch", { name });

it("fixes grammar and uses a style only when a person wants that", async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Dictation" }));
  await screen.findByText("Dictated text");
  expect(toggle("Format automatically")).toBeChecked();
  expect(toggle("Fix grammar")).not.toBeChecked();
  expect(screen.queryByRole("combobox", { name: "Style" })).toBeNull();

  await user.click(toggle("Fix grammar"));
  await waitFor(() => expect(writing().fixGrammar).toBe(true));
  await user.click(toggle("Writing style"));
  await user.click(await screen.findByRole("combobox", { name: "Style" }));
  await user.click(await screen.findByRole("option", { name: "My own" }));
  await user.type(await screen.findByLabelText("My own style"), "As a short email");
  await user.tab();
  await waitFor(() =>
    expect(writing()).toEqual({
      format: true,
      fixGrammar: true,
      restyle: true,
      style: "own",
      ownStyle: "As a short email",
      symbols: true,
      sendByVoice: false,
      autoSend: false,
      appStyles: [],
    }),
  );
  await user.click(toggle("Writing style"));
  await waitFor(() => expect(writing().restyle).toBe(false));
  expect(writing().ownStyle).toBe("As a short email");
});

it("sends by voice only when a person wants that, and gives an app its own style", async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Dictation" }));
  await screen.findByText("Dictated text");
  expect(toggle("Emoji and tags")).toBeChecked();
  await user.click(toggle("Emoji and tags"));
  await waitFor(() => expect(writing().symbols).toBe(false));
  expect(toggle("Send when I say “send it”")).not.toBeChecked();
  await user.click(toggle("Send when I say “send it”"));
  await waitFor(() => expect(writing().sendByVoice).toBe(true));
  expect(toggle("Send automatically")).not.toBeChecked();
  await user.click(toggle("Send automatically"));
  await waitFor(() => expect(writing().autoSend).toBe(true));

  expect(screen.queryByRole("button", { name: "Add App" })).toBeNull();
  await user.click(toggle("Writing style"));
  await user.click(await screen.findByRole("button", { name: "Add App" }));
  await user.click(await screen.findByRole("menuitem", { name: "Mail" }));
  await waitFor(() => expect(writing().appStyles).toEqual([{ app: "com.apple.mail", name: "Mail", style: "polished" }]));
  await user.click(await screen.findByRole("combobox", { name: "Style in Mail" }));
  await user.click(await screen.findByRole("option", { name: "Professional" }));
  await waitFor(() => expect(writing().appStyles[0]?.style).toBe("professional"));
  await user.click(button("Add App"));
  await screen.findByRole("menuitem", { name: "Notes" });
  expect(screen.queryByRole("menuitem", { name: "Mail" })).toBeNull();
  await user.keyboard("{Escape}");
  await user.click(await screen.findByRole("button", { name: "Remove Mail" }));
  await waitFor(() => expect(writing().appStyles).toEqual([]));
});
