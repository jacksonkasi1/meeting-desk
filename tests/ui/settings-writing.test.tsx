import { screen, waitFor } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const writing = () => backend.state.settings.writing;
const toggle = (name: string) => screen.getByRole("switch", { name });

async function open() {
  const user = await renderApp();
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Dictation" }));
  await screen.findByText("Dictated text");
  const choose = async (label: string, option: string) => {
    await user.click(await screen.findByRole("combobox", { name: label }));
    await user.click(await screen.findByRole("option", { name: option }));
  };
  return { user, choose };
}

it("tidies with one switch, and writes nothing anew until a person wants that", async () => {
  const { user, choose } = await open();
  expect(toggle("Tidy up my words")).toBeChecked();
  expect(screen.getByRole("combobox", { name: "Writing style" })).toHaveTextContent("My own words");
  await user.click(toggle("Tidy up my words"));
  await waitFor(() => expect(writing()).toMatchObject({ format: false, fixGrammar: false }));
  await user.click(toggle("Tidy up my words"));
  await waitFor(() => expect(writing()).toMatchObject({ format: true, fixGrammar: true }));

  await choose("Writing style", "As I describe");
  await user.type(await screen.findByLabelText("How my text should look"), "As a short email");
  await user.tab();
  await waitFor(() =>
    expect(writing()).toEqual({
      format: true,
      fixGrammar: true,
      rewrite: true,
      style: "own",
      ownStyle: "As a short email",
      symbols: true,
      sendByVoice: false,
      autoSend: false,
      appStyles: [],
    }),
  );
  await choose("Writing style", "My own words");
  await waitFor(() => expect(writing().style).toBe("polished"));
  expect(writing().ownStyle).toBe("As a short email");
});

it("sends by voice only when a person wants that, and gives an app its own style", async () => {
  const { user, choose } = await open();
  expect(toggle("Emoji and tags")).toBeChecked();
  await user.click(toggle("Emoji and tags"));
  await waitFor(() => expect(writing().symbols).toBe(false));
  expect(toggle("Send when I say “send it”")).not.toBeChecked();
  await user.click(toggle("Send when I say “send it”"));
  await waitFor(() => expect(writing().sendByVoice).toBe(true));
  expect(toggle("Send automatically")).not.toBeChecked();
  await user.click(toggle("Send automatically"));
  await waitFor(() => expect(writing().autoSend).toBe(true));

  await user.click(await screen.findByRole("button", { name: "Add App" }));
  await user.click(await screen.findByRole("menuitem", { name: "Mail" }));
  await waitFor(() => expect(writing().appStyles).toEqual([{ app: "com.apple.mail", name: "Mail", style: "polished" }]));
  expect(writing()).toMatchObject({ rewrite: true, style: "polished" });
  await choose("Style in Mail", "Professional");
  await waitFor(() => expect(writing().appStyles[0]?.style).toBe("professional"));
  await user.click(button("Add App"));
  await screen.findByRole("menuitem", { name: "Notes" });
  expect(screen.queryByRole("menuitem", { name: "Mail" })).toBeNull();
  await user.keyboard("{Escape}");
  await user.click(await screen.findByRole("button", { name: "Remove Mail" }));
  await waitFor(() => expect(writing().appStyles).toEqual([]));
});
