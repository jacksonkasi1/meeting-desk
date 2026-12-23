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

it("opens on the model in use, without listing bundled ones", async () => {
  await openModels();
  const main = group("Turning speech into text");
  expect(main.getByRole("heading", { name: "Whisper Large v3" })).toBeVisible();
  expect(main.getByText("In Use")).toBeVisible();
  expect(main.getByText("Recommended for this Mac")).toBeVisible();
  expect(screen.getAllByText("Recommended for this Mac")).toHaveLength(1);
  expect(screen.queryByText("Silero VAD")).toBeNull();
});

it("groups the others: installed first, then by language", async () => {
  await openModels();
  expect(screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual([
    "Turning speech into text",
    "Also on this Mac",
    "For English, Hindi and Tamil",
    "For Hindi or Tamil, not both",
    "Telling speakers apart",
  ]);
  expect(names("Also on this Mac")).toEqual(["Parakeet v3", "Tamil fine-tune"]);
});

it("offers the recommended model with its size when none is installed", async () => {
  const { user } = await openModels("no-model");
  const main = group("Start with this one");
  expect(main.getByText("Recommended for this Mac")).toBeVisible();
  await user.click(main.getByRole("button", { name: "Download 3.1 GB" }));
  expect(backend.called("download_model")).toEqual([{ id: "whisper-large-v3" }]);
  expect(await main.findByRole("progressbar", { name: "Downloading Whisper Large v3" })).toBeVisible();
});

it("says which languages are missing before switching", async () => {
  const { user, open } = await openModels();
  const ratings = row("Parakeet v3").getAllByRole("listitem").map((item) => item.textContent);
  expect(ratings).toEqual(["English great", "Hindi not supported", "Tamil not supported", "Speed very fast"]);
  await open("Parakeet v3");
  expect(row("Parakeet v3").getByText(/^English, Bulgarian, Czech, .* Polish and Spanish$/)).toBeVisible();
  await user.click(row("Parakeet v3").getByRole("button", { name: "Use This Model" }));
  expect(await group("Turning speech into text").findByRole("button", { name: "Parakeet v3" })).toBeVisible();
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

it("downloads, cancels and removes a model", async () => {
  const { user } = await openModels();
  await user.click(row("Whisper Small").getByRole("button", { name: /^Download/ }));
  await user.click(await row("Whisper Small").findByRole("button", { name: "Cancel" }));
  expect(await row("Whisper Small").findByRole("button", { name: /^Download/ })).toBeEnabled();

  await user.click(row("Parakeet v3").getByRole("button", { name: /^Remove/ }));
  expect(screen.getByRole("alertdialog")).toHaveTextContent("You can download it again later.");
  backend.failNext("remove_model", { code: "invalid_state", message: "This model is busy.", action: null });
  await user.click(button("Remove"));
  expect(await screen.findByText("This model is busy.")).toBeVisible();
  await user.click(button("Remove"));
  expect(await row("Parakeet v3").findByRole("button", { name: /^Download/ })).toBeEnabled();
});

it("explains a failed download and offers another try", async () => {
  const { user } = await openModels();
  expect(row("Whisper Medium").getByRole("alert")).toHaveTextContent("The downloaded file is damaged.");
  await user.click(row("Whisper Medium").getByRole("button", { name: /^Try Again/ }));
  expect(backend.called("download_model")).toEqual([{ id: "whisper-medium" }]);
});

it("shows the space each downloaded model takes, and nothing to remove on others", async () => {
  await openModels();
  expect(row("Whisper Large v3").getByRole("button", { name: "Remove 3.1 GB" })).toBeVisible();
  expect(row("Whisper Small").queryByRole("button", { name: /^Remove/ })).toBeNull();
});

it("removes what an interrupted download left behind", async () => {
  const { user } = await openModels();
  const small = backend.state.models.find((m) => m.descriptor.name === "Whisper Small");
  await act(async () => {
    Object.assign(small ?? {}, { diskBytes: 200_000_000 });
    backend.emit("models-changed");
  });
  await user.click(await row("Whisper Small").findByRole("button", { name: "Remove 200 MB" }));
  await user.click(button("Remove"));
  await waitFor(() => expect(row("Whisper Small").queryByRole("button", { name: /^Remove/ })).toBeNull());
});

it("removes the one in use and carries on with another", async () => {
  const { user } = await openModels();
  await user.click(row("Whisper Large v3").getByRole("button", { name: /^Remove/ }));
  expect(screen.getByRole("alertdialog")).toHaveTextContent("Meeting Desk will use Parakeet v3 instead.");
  await user.click(button("Remove"));
  expect(await group("Turning speech into text").findByRole("button", { name: "Parakeet v3" })).toBeVisible();
  expect(backend.called("activate_model")).toHaveLength(0);
  expect(backend.called("remove_model")).toEqual([{ id: "whisper-large-v3" }]);
});

it("removes the only model after saying what stops working", async () => {
  const { user } = await openModels();
  const speakers = () => group("Telling speakers apart");
  await user.click(speakers().getByRole("button", { name: /^Remove/ }));
  expect(screen.getByRole("alertdialog")).toHaveTextContent("new transcripts won't tell speakers apart");
  await user.click(button("Remove"));
  expect(await speakers().findByRole("button", { name: /^Download/ })).toBeVisible();
  expect(backend.called("activate_model")).toHaveLength(0);
});

it("reports a failed switch and allows another try", async () => {
  const { user } = await openModels();
  const use = () => row("Tamil fine-tune").getByRole("button", { name: "Use This Model" });
  backend.failNext("activate_model", { code: "insufficient_memory", message: "Not enough memory for this model.", action: "Close other apps." });
  await user.click(use());
  expect((await screen.findAllByText("Not enough memory for this model."))[0]).toBeVisible();
  expect(use()).toBeEnabled();
});

it("warns when a model needs more memory than the Mac has", async () => {
  await openModels();
  expect(row("Voice XL").getByText("Needs more memory than this Mac has")).toBeVisible();
  expect(row("Qwen3 ASR 1.7B").getByText(/may slow other apps/)).toBeVisible();
});

it("keeps technical details and upkeep out of the way", async () => {
  const { user, open } = await openModels();
  await open("Whisper Large v3");
  expect(screen.queryByText("whisper.cpp")).toBeNull();
  await user.click(button("Technical details"));
  expect(screen.getByText("whisper.cpp")).toBeVisible();
  await user.click(button("Check Files"));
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
  expect(row("Whisper Small").getByRole("button", { name: /^Download/ })).toBeDisabled();
  expect(button("Import Local Model")).toBeEnabled();
});
