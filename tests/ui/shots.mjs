// The states captured by screenshots.mjs: a mock scenario and the steps to
// reach the state.
const nav = (page, name) => page.getByRole("navigation").getByRole("button", { name }).click();
const button = (page, name) => page.getByRole("button", { name }).first().click();
const item = (page, name) => page.getByRole("menuitem", { name }).click();

const meeting = (title) => (page) => page.getByRole("main").getByRole("button", { name: title, exact: true }).click();
const review = meeting("Vendor onboarding review");
const settings = (tab) => async (page) => {
  await nav(page, "Settings");
  await page.getByRole("tab", { name: tab }).click();
};
const row = (page, nth) => page.getByRole("listitem").filter({ has: page.locator("time") }).nth(nth);
const then = (...steps) => async (page) => {
  for (const step of steps) await step(page);
};
const model = (name) => async (page) => {
  await nav(page, "AI Models");
  await button(page, name);
};
const more = (page) => button(page, "More actions");

/** With nothing in progress only the menu bar leads there. */
const openQueue = (page) => page.evaluate(async () => {
  const { bus } = await import("/tests/ui/mock/bus.ts");
  bus.emit("navigate", "/queue");
});

export const SHOTS = {
  "01-meetings": {},
  "02-meetings-empty": { scenario: "empty" },
  "03-meetings-search": { act: async (p) => {
    await p.getByRole("searchbox").fill("retention");
    await p.waitForTimeout(400);
  } },
  "04-meetings-no-results": { act: async (p) => {
    await p.getByRole("searchbox").fill("zebra");
    await p.waitForTimeout(400);
  } },
  "05-meetings-menu": { act: (p) => button(p, "More actions for Customer interview") },
  "06-meetings-rename": { act: then((p) => button(p, "More actions for Incident"), (p) => item(p, "Rename")) },
  "07-meetings-delete": { act: then((p) => button(p, "More actions for Incident"), (p) => item(p, "Delete")) },
  "07b-meetings-filter": { act: (p) => button(p, "Filter") },
  "07c-meetings-filtered": { act: async (p) => {
    await button(p, "Filter");
    await p.getByRole("menuitemradio", { name: "Needs review" }).click();
  } },
  "07d-meetings-hover": { act: async (p) => {
    await p.getByRole("button", { name: "Weekly operations sync", exact: true }).hover();
    await p.waitForTimeout(400);
  } },
  "07e-meetings-folder-menu": { act: (p) => button(p, /is in Risk committee/) },
  "07f-folders": { act: (p) => p.getByRole("tab", { name: "Folders" }).click() },
  "07g-folder": { act: async (p) => {
    await p.getByRole("tab", { name: "Folders" }).click();
    await button(p, "Risk committee");
  } },
  "07h-folder-empty": { act: async (p) => {
    await p.getByRole("tab", { name: "Folders" }).click();
    await button(p, "Hiring");
  } },
  "07i-details": { act: then((p) => button(p, "More actions for Weekly"), (p) => item(p, "Details")) },
  "07j-sidebar-small": { scenario: "live", act: (p) => button(p, "Hide sidebar") },
  "08-boot-error": { scenario: "boot-error" },
  "09-help": { act: (p) => button(p, "Help") },
  "10-start": { act: async (p) => {
    await button(p, "Start Recording");
    await p.waitForTimeout(3000);
  } },
  "11-start-change": { scenario: "live", act: then((p) => button(p, /Board preparation/), (p) => button(p, /^Microphone and language/), (p) => p.getByRole("checkbox", { name: /USB/ }).click()) },
  "12-start-change-advanced": { scenario: "recording", act: then((p) => button(p, /Board preparation/), (p) => button(p, /^Microphone and language/), (p) => button(p, "Advanced")) },
  "12b-start-change-call-denied": { scenario: "call-denied", act: then((p) => button(p, "Start Recording"), (p) => button(p, /^Microphone and language/)) },
  "12c-call-not-recorded": { scenario: "call-denied", act: async (p) => {
    await button(p, "Start Recording");
    await p.getByText(/aren't being recorded/).waitFor();
  } },
  "13-start-denied": { scenario: "mic-denied", act: (p) => button(p, "Start Recording") },
  "14-start-no-microphone": { scenario: "mic-none", act: (p) => button(p, "Start Recording") },
  "15-start-silent": { scenario: "mic-silent", act: async (p) => {
    await button(p, "Start Recording");
    await p.getByText(/No sound is coming/).waitFor({ timeout: 9000 });
  } },
  "16-start-warnings": { scenario: "no-model", act: async (p) => {
    await button(p, "Start Recording");
    await p.waitForTimeout(1500);
  } },
  "17-import": { act: (p) => button(p, "Import Audio") },
  "17b-import-advanced": { act: then((p) => button(p, "Import Audio"), (p) => button(p, "Advanced")) },
  "20-recording": { scenario: "recording", act: async (p) => {
    await button(p, /Board preparation/);
    await p.waitForTimeout(6000);
  } },
  "21-recording-paused": { scenario: "recording", act: async (p) => {
    await button(p, /Board preparation/);
    await p.waitForTimeout(2500);
    await button(p, "Pause");
  } },
  "22-recording-warnings": { scenario: "warnings", act: async (p) => {
    await button(p, /Board preparation/);
    await p.waitForTimeout(3000);
  } },
  "23-live": { scenario: "live", act: async (p) => {
    await button(p, /Board preparation/);
    await p.waitForTimeout(5000);
  } },
  "24-live-starting": { scenario: "live-starting", act: (p) => button(p, /Board preparation/) },
  "25-live-behind": { scenario: "live-behind", act: async (p) => {
    await button(p, /Board preparation/);
    await p.waitForTimeout(3000);
  } },
  "26-live-off": { scenario: "live-off", act: async (p) => {
    await button(p, /Board preparation/);
    await p.waitForTimeout(3000);
  } },
  "27-live-scrolled": { scenario: "live", act: async (p) => {
    await button(p, /Board preparation/);
    await p.waitForTimeout(2000);
    await p.getByRole("log").evaluate((e) => e.scrollTo(0, 200));
  } },
  "28-live-draft": { scenario: "live", act: async (p) => {
    await button(p, /Board preparation/);
    await p.waitForTimeout(1000);
    await button(p, "Stop Recording");
  } },
  "30-transcript": { act: review },
  "31-transcript-hover": { act: then(review, (p) => row(p, 2).hover()) },
  "32-transcript-edit": { act: async (p) => {
    await review(p);
    await row(p, 6).hover();
    await row(p, 6).getByRole("button", { name: "Edit text" }).click();
  } },
  "33-transcript-speaker-menu": { act: async (p) => {
    await review(p);
    await row(p, 1).hover();
    await row(p, 1).getByRole("button", { name: "Change speaker" }).click();
  } },
  "34-transcript-search": { act: async (p) => {
    await review(p);
    await p.keyboard.press("Meta+f");
    await p.getByRole("searchbox", { name: "Search transcript" }).fill("vendor");
  } },
  "35-transcript-flagged": { act: async (p) => {
    await review(p);
    await button(p, /to check/);
    await button(p, "Next flagged");
  } },
  "36-transcript-filter": { act: then(review, (p) => button(p, "Priya Raman")) },
  "37-edit-speakers": { act: then(review, (p) => button(p, "Edit Speakers")) },
  "38-merge": { act: async (p) => {
    await review(p);
    await button(p, "Edit Speakers");
    await button(p, "Merge Speaker 2");
    await item(p, "Priya Raman");
  } },
  "39-transcript-more": { act: then(review, more) },
  "40-finish-review": { act: then(review, (p) => button(p, "Finish Review")) },
  "41-transcribe-again": { act: then(review, more, (p) => item(p, "Transcribe again")) },
  "42-long": { act: async (p) => {
    await p.getByRole("button", { name: /All-day strategy/ }).first().click();
    await p.getByTestId("transcript-scroller").evaluate((e) => e.scrollTo(0, 90000));
  } },
  "43-audio-removed": { act: meeting("Incident review") },
  "44-audio-stuck": { act: meeting("Legal briefing") },
  "45-processing": { act: meeting("Quarterly risk committee") },
  "46-queued": { act: meeting("Hiring panel, platform engineer") },
  "47-failed": { act: meeting("Customer interview, Coimbatore branch") },
  "48-cancelled": { act: meeting("Design critique") },
  "49-interrupted": { act: meeting("Audit preparation") },
  "50-key-lost": { act: meeting("Compensation discussion") },
  "51-no-speech": { act: meeting("Room test") },
  "52-again-running": { act: async (p) => {
    await review(p);
    await more(p);
    await item(p, "Transcribe again");
    await button(p, "Transcribe Again");
  } },
  "53-no-speakers": { scenario: "no-speaker-model", act: meeting("Weekly operations sync") },
  "60-queue": { act: (p) => nav(p, /^Transcribing/) },
  "61-queue-empty": { scenario: "empty", act: openQueue },
  "70-models": { act: (p) => nav(p, "AI Models") },
  "71-models-offline": { scenario: "offline", act: model(/^Whisper Small/) },
  "72-models-missing-language": { act: model(/^Parakeet/) },
  "73-models-remove": { act: then(model(/^Parakeet v3$/), (p) => button(p, "More actions for Parakeet v3"), (p) => item(p, /^Remove/)) },
  "74-models-downloading": { act: model(/^Whisper Large v3 Turbo/) },
  "75-models-failed": { act: model(/^Whisper Medium/) },
  "76-models-technical": { act: then(model("Whisper Large v3"), (p) => button(p, "Technical details")) },
  "77-models-imported": { act: model(/^Tamil fine-tune/) },
  "78-models-too-big": { act: model(/^Voice XL/) },
  "79-models-none": { scenario: "no-model", act: (p) => nav(p, "AI Models") },
  "79b-models-speaker": { act: model(/^Pyannote/) },
  "79c-models-no-speaker": { scenario: "no-speaker-model", act: (p) => nav(p, "AI Models") },
  "80-settings-general": { act: settings("General") },
  "81-settings-recording": { act: then(settings("Recording"), (p) => button(p, "Test Microphones")) },
  "81b-settings-call-denied": { scenario: "call-denied", act: settings("Recording") },
  "82-settings-recording-advanced": { act: then(settings("Recording"), (p) => button(p, "Advanced")) },
  "82b-settings-live-unsupported": { scenario: "live-off", act: settings("Recording") },
  "83-settings-privacy": { act: settings("Privacy") },
  "84-settings-memory-only": { scenario: "no-model", act: then(settings("Privacy"), (p) => button(p, "Advanced")) },
  "86-settings-disk-missing": { scenario: "disk-missing", act: settings("Privacy") },
  "87-settings-delete": { act: async (p) => {
    await settings("Privacy")(p);
    await p.getByRole("combobox", { name: "Delete transcripts" }).click();
    await p.getByRole("option", { name: "After 90 days" }).click();
  } },
  "90-toast": { act: then(model(/^Parakeet v3$/), (p) => button(p, "Use Model")) },
};
