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
    expect(writing()).toEqual({ format: true, fixGrammar: true, restyle: true, style: "own", ownStyle: "As a short email" }),
  );
  await user.click(toggle("Writing style"));
  await waitFor(() => expect(writing().restyle).toBe(false));
  expect(writing().ownStyle).toBe("As a short email");
});
