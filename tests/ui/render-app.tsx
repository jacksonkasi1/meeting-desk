import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { App } from "@/app/app";
import { backend } from "./mock/backend";
import type { Scenario } from "./mock/state";

/** Renders the whole app against the mock backend. */
export async function renderApp(scenario: Scenario = "default", prepare?: () => void) {
  backend.reset(scenario);
  prepare?.();
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole("navigation");
  return user;
}

export async function openTranscript(title = "Vendor onboarding review") {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: title }));
  await screen.findByRole("list", { name: "Transcript" });
  return user;
}

export const button = (name: string | RegExp) => screen.getByRole("button", { name });

/** Chooses something from the "…" menu of the page. */
export async function chooseMore(user: ReturnType<typeof userEvent.setup>, name: string | RegExp) {
  await user.click(button("More actions"));
  await user.click(await screen.findByRole("menuitem", { name }));
}
