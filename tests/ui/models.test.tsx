import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

async function openModels(scenario?: Scenario) {
  const user = await renderApp(scenario);
  await user.click(button("AI Models"));
  await screen.findByRole("heading", { name: "Whisper Large v3" });
  const open = (name: string) => user.click(button(name));
  return { user, open };
}

/** The row of a model, with its details if they are open. */
const row = (name: string) => within(button(name).closest("li") ?? document.body);
const group = (name: string) => within(screen.getByRole("region", { name }));
const names = (title: string) => group(title).getAllByRole("heading", { level: 3 }).map((h) => h.textContent);
const openModelMenu = async (user: Awaited<ReturnType<typeof renderApp>>, name: string) => {
  await user.click(screen.getByRole("button", { name: `More actions for ${name}` }));
  return within(await screen.findByRole("menu"));
};

it("opens on the model in use, without listing bundled ones", async () => {
  await openModels();
  const main = group("Active model");
  expect(main.getByRole("heading", { name: "Whisper Large v3" })).toBeVisible();
  expect(main.getByText("In Use")).toBeVisible();
  expect(main.getByText("Recommended")).toBeVisible();
  expect(main.getAllByText("Recommended")).toHaveLength(1);
  // One for speech and one for summaries.
  expect(screen.getAllByText("Recommended")).toHaveLength(2);
  expect(screen.queryByText("Silero VAD")).toBeNull();
});

it("groups the others compactly: installed first, then available, speakers and summaries", async () => {
  await openModels();
  expect(within(screen.getByRole("main")).getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual([
    "Active model",
    "Installed",
    "Available",
    "Speakers",
    "Summaries and Assistant",
  ]);
  expect(names("Installed")).toEqual(["Parakeet v3", "Tamil fine-tune"]);
});

it("offers the recommended model when none is installed", async () => {
  const { user } = await openModels("no-model");
  const main = group("Start here");
  expect(main.getByText("Recommended")).toBeVisible();
  await user.click(main.getByRole("button", { name: "Download" }));
  expect(backend.called("download_model")).toEqual([{ id: "whisper-large-v3" }]);
  expect(await main.findByRole("progressbar", { name: "Downloading Whisper Large v3" })).toBeVisible();
});

it("shows compact metrics and full languages before switching", async () => {
  const { user, open } = await openModels();
  expect(row("Parakeet v3").getByText("EN + 9 European")).toBeVisible();
  expect(row("Parakeet v3").getByText("Very fast")).toBeVisible();
  expect(row("Parakeet v3").getByText("640 MB")).toBeVisible();
  await open("Parakeet v3");
  expect(row("Parakeet v3").getByText(/^English, Bulgarian, Czech, .* Polish and Spanish$/)).toBeVisible();
  await user.click(row("Parakeet v3").getByRole("button", { name: "Use Model" }));
  expect(await group("Active model").findByRole("button", { name: "Parakeet v3" })).toBeVisible();
  expect(backend.called("activate_model")).toEqual([{ id: "parakeet" }]);
});

it("shows accuracy per language in the details", async () => {
  const { open } = await openModels();
  await open("Whisper Large v3");
  expect(screen.getByText(/^English 97, Hindi 86, Tamil 78\./)).toBeVisible();
  expect(button("Whisper Large v3")).toHaveAttribute("aria-expanded", "true");
  await open("Whisper Large v3");
  expect(screen.queryByText(/^English 97, Hindi 86, Tamil 78\./)).toBeNull();
});

it("downloads, cancels and removes a model via the more menu", async () => {
  const { user } = await openModels();
  await user.click(row("Whisper Small").getByRole("button", { name: "Download" }));
  await user.click(await row("Whisper Small").findByRole("button", { name: "Cancel" }));
  expect(await row("Whisper Small").findByRole("button", { name: "Download" })).toBeEnabled();

  const menu = await openModelMenu(user, "Parakeet v3");
  await user.click(menu.getByRole("menuitem", { name: /Remove \(640 MB\)/ }));
  expect(screen.getByRole("alertdialog")).toHaveTextContent("You can download it again later.");
  backend.failNext("remove_model", { code: "invalid_state", message: "This model is busy.", action: null });
  await user.click(button("Remove Model"));
  expect(await screen.findByText("This model is busy.")).toBeVisible();
  await user.click(button("Remove Model"));
  expect(await row("Parakeet v3").findByRole("button", { name: "Download" })).toBeEnabled();
});

it("explains a failed download and offers another try", async () => {
  const { user } = await openModels();
  expect(row("Whisper Medium").getByRole("alert")).toHaveTextContent("The downloaded file is damaged.");
  await user.click(row("Whisper Medium").getByRole("button", { name: "Try Again" }));
  expect(backend.called("download_model")).toEqual([{ id: "whisper-medium" }]);
});

it("shows Remove in the more menu only for downloaded models", async () => {
  const { user } = await openModels();
  const largeMenu = await openModelMenu(user, "Whisper Large v3");
  expect(largeMenu.getByRole("menuitem", { name: "Remove (3.1 GB)…" })).toBeVisible();
  await user.keyboard("{Escape}");
  // Nothing of this one is on the Mac, so there is nothing to choose either.
  expect(screen.queryByRole("button", { name: "More actions for Whisper Small" })).toBeNull();
});

it("removes what an interrupted download left behind", async () => {
  const { user } = await openModels();
  const small = backend.state.models.find((m) => m.descriptor.name === "Whisper Small");
  await act(async () => {
    Object.assign(small ?? {}, { diskBytes: 200_000_000 });
    backend.emit("models-changed");
  });
  const menu = await openModelMenu(user, "Whisper Small");
  await user.click(menu.getByRole("menuitem", { name: "Remove (200 MB)…" }));
  await user.click(button("Remove Model"));
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: "More actions for Whisper Small" })).toBeNull(),
  );
});

it("removes the one in use and carries on with another", async () => {
  const { user } = await openModels();
  const menu = await openModelMenu(user, "Whisper Large v3");
  await user.click(menu.getByRole("menuitem", { name: /^Remove/ }));
  expect(screen.getByRole("alertdialog")).toHaveTextContent("Meeting Desk will use Parakeet v3 instead.");
  await user.click(button("Remove Model"));
  expect(await group("Active model").findByRole("button", { name: "Parakeet v3" })).toBeVisible();
  expect(backend.called("activate_model")).toHaveLength(0);
  expect(backend.called("remove_model")).toEqual([{ id: "whisper-large-v3" }]);
});

it("removes the only model after saying what stops working", async () => {
  const { user } = await openModels();
  const speakers = () => group("Speakers");
  const menu = await openModelMenu(user, "Pyannote 3.0 with WeSpeaker");
  await user.click(menu.getByRole("menuitem", { name: /^Remove/ }));
  expect(screen.getByRole("alertdialog")).toHaveTextContent("new transcripts won't tell speakers apart");
  await user.click(button("Remove Model"));
  expect(await speakers().findByRole("button", { name: "Download" })).toBeVisible();
  expect(backend.called("activate_model")).toHaveLength(0);
});

it("reports a failed switch and allows another try", async () => {
  const { user } = await openModels();
  const use = () => row("Tamil fine-tune").getByRole("button", { name: "Use Model" });
  backend.failNext("activate_model", { code: "insufficient_memory", message: "Not enough memory for this model.", action: "Close other apps." });
  await user.click(use());
  expect((await screen.findAllByText("Not enough memory for this model."))[0]).toBeVisible();
  expect(use()).toBeEnabled();
});

it("warns when a model needs more memory than the Mac has", async () => {
  await openModels();
  expect(row("Voice XL").getByText("Too large")).toBeVisible();
  expect(row("Qwen3 ASR 1.7B").getByText("Heavy")).toBeVisible();
});

it("keeps technical details and upkeep out of the way", async () => {
  const { user, open } = await openModels();
  await open("Whisper Large v3");
  expect(screen.queryByText("whisper.cpp")).toBeNull();
  await user.click(button("Technical details"));
  expect(screen.getByText("whisper.cpp")).toBeVisible();
  await user.click(button("Show in Finder"));
  await waitFor(() => expect(backend.called("reveal_model")).toEqual([{ id: "whisper-large-v3" }]));
  await user.click(button("More actions for Whisper Large v3"));
  await user.click(await screen.findByRole("menuitem", { name: "Check Files" }));
  await waitFor(() => expect(backend.called("verify_model")).toHaveLength(1));
  await user.click(button("Free Up Memory"));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Free Up Memory" })).toBeNull());
});

it("says that an imported model was not checked", async () => {
  const { user, open } = await openModels();
  await open("Tamil fine-tune");
  await user.click(button("Technical details"));
  expect(screen.getByText("Imported, not checked by Meeting Desk")).toBeVisible();
});

it("moves through the models with the arrow keys", async () => {
  const { user } = await openModels();
  act(() => button("Whisper Large v3").focus());
  await user.keyboard("{ArrowDown}{Enter}");
  expect(button("Parakeet v3")).toHaveFocus();
  expect(button("Parakeet v3")).toHaveAttribute("aria-expanded", "true");
});

it("blocks downloads but not imports when the network is blocked", async () => {
  await openModels("offline");
  expect(screen.getByText(/Network access is blocked/)).toBeVisible();
  expect(row("Whisper Small").getByRole("button", { name: "Download" })).toBeDisabled();
  expect(button("Import Local Model")).toBeEnabled();
});

it("expands and collapses details when clicking the chevron directly", async () => {
  const { user } = await openModels();
  const item = screen.getByRole("heading", { name: "Parakeet v3", level: 3 }).closest("li");
  const chevron = item ? Array.from(item.querySelectorAll("button")).at(-1) : undefined;
  expect(chevron).toBeDefined();
  if (!chevron) return;
  expect(button("Parakeet v3")).toHaveAttribute("aria-expanded", "false");
  await user.click(chevron);
  expect(button("Parakeet v3")).toHaveAttribute("aria-expanded", "true");
  await user.click(chevron);
  expect(button("Parakeet v3")).toHaveAttribute("aria-expanded", "false");
});

it("colours speed lightning icons for slow, fast and very fast models", async () => {
  await openModels();
  const iconOf = (name: string) =>
    screen.getByRole("heading", { name, level: 3 }).closest("li")?.querySelector('[title="Speed"] svg');
  expect(iconOf("Qwen3 ASR 1.7B")).toHaveClass("text-speed-slow");
  expect(iconOf("Whisper Large v3")).toHaveClass("text-speed-fast");
  expect(iconOf("Parakeet v3")).toHaveClass("text-speed-very-fast");
});

it("lists the models that write summaries by use and fit, with their size", async () => {
  await openModels();
  expect(names("Summaries and Assistant")).toEqual(["Gemma 4 12B", "Ministral 8B", "Gemma 4 4B", "Qwen 4 32B"]);
  expect(row("Gemma 4 12B").getByText("In Use")).toBeVisible();
  // The larger of two recommended models that both run well here.
  expect(row("Gemma 4 12B").getByText("Recommended")).toBeVisible();
  expect(row("Gemma 4 4B").queryByText("Recommended")).toBeNull();
  expect(row("Gemma 4 4B").getByText("2.9 GB")).toBeVisible();
  expect(row("Qwen 4 32B").getByText("Heavy")).toBeVisible();
});

it("claims no speed, accuracy or languages for a summary model", async () => {
  const { open } = await openModels();
  await open("Gemma 4 12B");
  const details = row("Gemma 4 12B");
  expect(details.getByText("Writes well in English, Hindi and Tamil.")).toBeVisible();
  expect(details.getByText("Space on disk")).toBeVisible();
  for (const claim of ["Speed", "Accuracy", "Languages", "Any language"]) {
    expect(details.queryByText(claim)).toBeNull();
    expect(details.queryByTitle(claim)).toBeNull();
  }
});

it("downloads, switches and removes summary models like the others", async () => {
  const { user } = await openModels();
  await user.click(row("Gemma 4 4B").getByRole("button", { name: "Download" }));
  expect(await row("Gemma 4 4B").findByRole("progressbar", { name: "Downloading Gemma 4 4B" })).toBeVisible();
  await user.click(row("Ministral 8B").getByRole("button", { name: "Use Model" }));
  expect(await row("Ministral 8B").findByText("In Use")).toBeVisible();
  // The speech model in use is another matter.
  expect(group("Active model").getByRole("heading", { name: "Whisper Large v3" })).toBeVisible();

  await user.click((await openModelMenu(user, "Gemma 4 12B")).getByRole("menuitem", { name: /^Remove/ }));
  await user.click(button("Remove Model"));
  await user.click((await openModelMenu(user, "Ministral 8B")).getByRole("menuitem", { name: /^Remove/ }));
  expect(screen.getByRole("alertdialog")).toHaveTextContent("meetings won't be summarised until you choose another");
});

it("does not ask for a summary model anywhere but in its own places", async () => {
  await openModels("no-summary-model");
  expect(group("Active model").getByRole("heading", { name: "Whisper Large v3" })).toBeVisible();
  expect(screen.queryByRole("button", { name: /Choose a model/ })).toBeNull();
  expect(screen.queryByText(/don't show who spoke/)).toBeNull();
});

it("goes to a kind of model and shows which one is in view", async () => {
  const { user } = await openModels();
  const bar = within(screen.getByRole("navigation", { name: "Kinds of models" }));
  const names = bar.getAllByRole("button").map((b) => b.textContent);
  expect(names).toEqual(["Speech", "Speakers", "Summaries and Assistant"]);
  expect(bar.getByRole("button", { name: "Speech" })).toHaveAttribute("aria-current", "location");

  await user.click(bar.getByRole("button", { name: "Summaries and Assistant" }));
  expect(bar.getByRole("button", { name: "Summaries and Assistant" })).toHaveAttribute("aria-current", "location");
  expect(bar.getByRole("button", { name: "Speech" })).not.toHaveAttribute("aria-current");
});
