import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { hintOf } from "@/features/settings/voice-shortcut-words";
import { VoiceShortcutSettings } from "@/features/settings/voice-shortcuts";
import { useSettings } from "@/stores/settings";
import { backend } from "./mock/backend";
import { button } from "./render-app";

function Panel() {
  const { settings, update } = useSettings();
  return settings && <VoiceShortcutSettings settings={settings} update={(patch) => void update(patch)} />;
}

async function open() {
  await useSettings.getState().load();
  render(<TooltipProvider><Panel /></TooltipProvider>);
  return userEvent.setup();
}
const saved = () => backend.state.settings.voiceShortcuts;
const say = () => screen.getByLabelText("When I say");
const write = () => screen.getByLabelText("Write this");
const submit = (name: string) => within(screen.getByRole("dialog")).getByRole("button", { name });

beforeEach(() => backend.reset());

it("adds a shortcut with several lines, changes it and removes it", async () => {
  const user = await open();
  await user.click(button("Add Shortcut"));
  expect(submit("Add")).toBeDisabled();
  await user.type(say(), " my  office address ");
  await user.type(write(), "1 Main Street{Enter}Chennai");
  await user.click(submit("Add"));
  await waitFor(() => expect(saved()).toEqual([{ say: "my office address", write: "1 Main Street\nChennai" }]));

  await user.click(button("Edit my office address"));
  await user.clear(write());
  await user.type(write(), "2 Main Street");
  await user.click(submit("Save"));
  await waitFor(() => expect(saved()[0]?.write).toBe("2 Main Street"));
  await user.click(button("Remove my office address"));
  await waitFor(() => expect(saved()).toEqual([]));
});

it("refuses words that mean something already", async () => {
  backend.state.settings.voiceShortcuts = [{ say: "office address", write: "x" }];
  backend.state.settings.dictionary = [{ heard: "cube a flow", write: "Kubeflow" }];
  const user = await open();
  await user.click(button("Add Shortcut"));
  await user.type(write(), "y");
  await user.type(say(), "Office address.");
  await user.click(submit("Add"));
  expect(screen.getByRole("alert")).toHaveTextContent("for another voice shortcut");
  await user.clear(say());
  await user.type(say(), "Cube a flow");
  await user.click(submit("Add"));
  expect(screen.getByRole("alert")).toHaveTextContent("already in your dictionary");
  expect(saved()).toHaveLength(1);
});

it("says how the words are used", () => {
  expect(hintOf("")).toMatch(/wouldn't say otherwise/);
  expect(hintOf("signature")).toBe("Say “insert signature”.");
  expect(hintOf("my office address")).toBe("Just say it while you talk.");
  expect(hintOf("office address")).toBe("Just say it while you talk.");
  expect(hintOf("My address")).toMatch(/replaced in normal sentences too/);
});
