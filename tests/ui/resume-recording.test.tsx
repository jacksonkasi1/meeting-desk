import { act, screen, waitFor } from "@testing-library/react";
import { expect, it } from "vitest";
import { useNav } from "@/stores/nav";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

async function open(title: string) {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: title }));
  await waitFor(() => expect(useNav.getState().route.name).toBe("transcript"));
  return user;
}

it("records a finished meeting further, in the same meeting", async () => {
  const user = await open("Weekly operations sync");
  await user.click(await screen.findByRole("button", { name: "Resume Recording" }));
  await waitFor(() => expect(backend.called("record_more")).toHaveLength(1));
  expect(backend.called("record_more")[0]).toMatchObject({ meetingId: "m-ready" });
  expect(backend.called("start_recording")).toHaveLength(0);
  // The time goes on after the 27 minutes it had.
  expect(await screen.findByRole("timer")).toHaveTextContent(/^27:0\d$/);
  expect(backend.state.recording?.title).toBe("Weekly operations sync");

  await user.click(button("Stop Recording"));
  await waitFor(() => expect(backend.state.recording).toBeNull());
  expect(backend.state.meetings.filter((m) => m.id === "m-ready")).toHaveLength(1);
  expect(useNav.getState().route).toMatchObject({ name: "transcript", id: "m-ready" });
});

it("still starts a new recording from the arrow beside it", async () => {
  const user = await open("Weekly operations sync");
  await screen.findByRole("button", { name: "Resume Recording" });
  await user.click(button("More ways to start"));
  await user.click(await screen.findByRole("menuitem", { name: /^Start a New Recording/ }));
  await waitFor(() => expect(backend.called("start_recording")).toHaveLength(1));
  expect(backend.called("record_more")).toHaveLength(0);
});

it("works for a meeting whose audio was erased", async () => {
  const user = await open("Incident review");
  await user.click(await screen.findByRole("button", { name: "Resume Recording" }));
  await waitFor(() => expect(backend.called("record_more")[0]).toMatchObject({ meetingId: "m-done" }));
});

it("is not offered for a file, nor while a meeting is being written", async () => {
  await open("Room test");
  expect(await screen.findByRole("button", { name: "Start Recording" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "Resume Recording" })).toBeNull();
  act(() => useNav.getState().go({ name: "transcript", id: "m-ready" }));
  expect(await screen.findByRole("button", { name: "Resume Recording" })).toBeVisible();
  act(() => useNav.getState().go({ name: "transcript", id: "m-processing" }));
  expect(await screen.findByRole("button", { name: "Start Recording" })).toBeVisible();
  // Leaving a finished meeting takes the offer away again.
  act(() => useNav.getState().go({ name: "transcript", id: "m-ready" }));
  await screen.findByRole("button", { name: "Resume Recording" });
  act(() => useNav.getState().go({ name: "meetings" }));
  expect(await screen.findByRole("button", { name: "Start Recording" })).toBeVisible();
});

it("says why it could not go on, and tries the same meeting again", async () => {
  const user = await open("Weekly operations sync");
  backend.failNext("record_more", { code: "invalid_state", message: "This meeting is being transcribed.", action: "Wait until it is ready." });
  await user.click(await screen.findByRole("button", { name: "Resume Recording" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("This meeting is being transcribed. Wait until it is ready.");
  expect(backend.state.recording).toBeNull();
  await user.click(button("Try Again"));
  await waitFor(() => expect(backend.called("record_more")).toHaveLength(2));
  expect(backend.called("start_recording")).toHaveLength(0);
  expect(backend.state.recording?.meetingId).toBe("m-ready");
});
