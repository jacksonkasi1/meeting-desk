import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { DictionarySettings } from "@/features/settings/dictionary";
import { MOST_WORDS } from "@/features/settings/dictionary-words";
import { useSettings } from "@/stores/settings";
import type { DictionaryWord } from "@/types";
import { backend } from "./mock/backend";
import { button } from "./render-app";

function Panel() {
  const { settings, update } = useSettings();
  return settings && <DictionarySettings settings={settings} update={(patch) => void update(patch)} />;
}

async function open(words: DictionaryWord[] = []) {
  backend.state.settings.dictionary = words;
  await useSettings.getState().load();
  render(<TooltipProvider><Panel /></TooltipProvider>);
  return userEvent.setup();
}
const saved = () => backend.state.settings.dictionary;
const write = () => screen.getByLabelText("Write it as");
const heard = () => screen.getByLabelText("Heard as (optional)");
const submit = (name: string) => within(screen.getByRole("dialog")).getByRole("button", { name });

beforeEach(() => backend.reset());

it("adds a word, changes it and removes it", async () => {
  const user = await open();
  expect(screen.getByText(/Nothing here yet/)).toBeInTheDocument();
  await user.click(button("Add Word"));
  expect(submit("Add")).toBeDisabled();
  await user.type(write(), " Kubeflow ");
  await user.type(heard(), "cube  a flow");
  await user.click(submit("Add"));
  await waitFor(() => expect(saved()).toEqual([{ heard: "cube a flow", write: "Kubeflow" }]));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.queryByText(/Nothing here yet/)).toBeNull();

  await user.click(button("Edit Kubeflow"));
  await user.clear(heard());
  await user.click(submit("Save"));
  await waitFor(() => expect(saved()).toEqual([{ heard: "", write: "Kubeflow" }]));

  await user.click(button("Remove Kubeflow"));
  await waitFor(() => expect(saved()).toEqual([]));
  expect(screen.getByText(/Nothing here yet/)).toBeInTheDocument();
});

it("refuses a word that is there already, and one without letters", async () => {
  const user = await open([{ heard: "", write: "Asha" }]);
  await user.click(button("Add Word"));
  await user.type(write(), "asha");
  await user.click(submit("Add"));
  expect(screen.getByRole("alert")).toHaveTextContent("already in your dictionary");
  await user.clear(write());
  await user.type(write(), "...");
  await user.click(submit("Add"));
  expect(screen.getByRole("alert")).toHaveTextContent("Use letters or digits.");
  expect(backend.called("update_settings")).toHaveLength(0);
});

it("shows the first of many, and takes no more when it is full", async () => {
  const user = await open(Array.from({ length: MOST_WORDS }, (_, n) => ({ heard: "", write: `Name ${n}` })));
  expect(button("Add Word")).toBeDisabled();
  expect(screen.queryByText("Name 9")).toBeNull();
  await user.click(button(`Show all ${MOST_WORDS}`));
  expect(screen.getByText("Name 9")).toBeInTheDocument();
});

it("says what learning looks at, and can be told not to", async () => {
  const user = await open();
  expect(screen.getByText(/saved to this list after three seconds.*for up to 30 seconds in other apps, and for two minutes in its own/)).toBeInTheDocument();
  const learn = screen.getByRole("switch", { name: "Learn words I correct" });
  expect(learn).toBeChecked();
  await user.click(learn);
  await waitFor(() => expect(backend.state.settings.learnWords).toBe(false));
});

it("takes several examples, separated by commas", async () => {
  const user = await open([{ heard: "cube a flow", write: "Kubeflow" }]);
  await user.click(button("Add Word"));
  await user.type(write(), "RK Meenaram");
  await user.type(heard(), "RKs meaner,Archie Mina Ram,  rks meaner, Cube a flow.");
  await user.click(submit("Add"));
  expect(screen.getByRole("alert")).toHaveTextContent("“cube a flow” is already in your dictionary");
  await user.clear(heard());
  await user.type(heard(), "RKs meaner,Archie Mina Ram,  rks meaner.");
  await user.click(submit("Add"));
  await waitFor(() => expect(saved()[0]).toEqual({ heard: "RKs meaner, Archie Mina Ram", write: "RK Meenaram" }));
  expect(screen.getByText("Archie Mina Ram")).toBeInTheDocument();
});

it("matches similar words only when it is turned on", async () => {
  const user = await open();
  const similar = screen.getByRole("switch", { name: "Match similar words" });
  expect(similar).not.toBeChecked();
  await user.click(similar);
  await waitFor(() => expect(backend.state.settings.matchSimilarWords).toBe(true));
});
