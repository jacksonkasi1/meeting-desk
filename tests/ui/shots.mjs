// The states captured by screenshots.mjs: a mock scenario and the steps to
// reach the state.
import { FLOAT_SHOTS } from "./shots-float.mjs";
import { SMALL_SHOTS } from "./shots-small.mjs";

const nav = (page, name) => page.getByRole("navigation").getByRole("button", { name }).click();
const button = (page, name) => page.getByRole("button", { name }).first().click();
/** The "…" of a row appears when the row is pointed at. */
const rowMenu = async (page, title) => {
  await page.getByRole("main").getByRole("button", { name: title, exact: true }).first().hover();
  await page.getByRole("button", { name: `More actions for ${title}` }).click();
};
const item = (page, name) => page.getByRole("menuitem", { name }).click();

const meeting = (title) => (page) => page.getByRole("main").getByRole("button", { name: title, exact: true }).click();
const review = meeting("Vendor onboarding review");
const summary = async (page) => {
  await review(page);
  await page.getByRole("tab", { name: "Summary" }).click();
};
const emit = (page, event, payload) => page.evaluate(async ([name, value]) => {
  const { bus } = await import("/tests/ui/mock/bus.ts");
  bus.emit(name, value);
}, [event, payload]);
const dropped = async (page, count) => {
  const names = Array.from({ length: count }, (_, i) => `Interview ${i + 1}.m4a`);
  const items = names.map((name) => ({ kind: "audio", name, path: `/Users/me/${name}` }));
  await emit(page, "files-dropped", { items, x: 600, y: 300 });
  await page.waitForTimeout(300);
};
/** The mock backend, as the page uses it. */
const mock = (page, change) => page.evaluate(`(async () => {
  const { backend } = await import("/tests/ui/mock/backend.ts");
  const { bus } = await import("/tests/ui/mock/bus.ts");
  ${change}
})()`);
const importing = (page) => mock(page, `
  // The files wait a moment before they are added.
  for (let i = 0; i < 60 && backend.state.jobs.filter((j) => j.meetingTitle.startsWith("Interview")).length < 2; i++) await new Promise((r) => setTimeout(r, 100));
  const jobs = backend.state.jobs.filter((j) => j.meetingTitle.startsWith("Interview"));
  Object.assign(jobs[0], { state: "completed" });
  Object.assign(backend.state.meetings.find((m) => m.id === jobs[0].meetingId), { status: "ready" });
  bus.emit("meetings-changed");
  Object.assign(jobs[1], { state: "transcribing", progress: 0.42 });
  bus.emit("jobs-changed");
  await new Promise((r) => setTimeout(r, 600));`);
const failImports = (page) => mock(page, `
  const invoke = backend.invoke.bind(backend);
  backend.invoke = async (command, args) => {
    if (command === "import_audio" && !args.path.includes("1.")) backend.failNext(command, { code: "audio_corrupted", message: "The file is damaged and can't be read.", action: null });
    return invoke(command, args);
  };`);
const connectOnline = (page) => mock(page, `
  const [assistant] = backend.state.onlineApps[0].models;
  backend.state.settings = { ...backend.state.settings, online: { connected: ["codex"], assistant, summaries: false } };
  bus.emit("settings-changed");`);
const voice = (service) => (page) => mock(page, `
  backend.state.voiceKeys.add("deepgram");
  const { settings } = backend.state;
  backend.state.settings = { ...settings, online: { ...settings.online, connected: ["codex"], voice: ${JSON.stringify(service)} } };
  bus.emit("settings-changed");`);
const summaryModels = async (page) => {
  await nav(page, "AI Models");
  await page.getByRole("tab", { name: "Summaries and Assistant" }).click();
  await page.getByText("Connect Codex or Antigravity").scrollIntoViewIfNeeded();
  await page.waitForTimeout(400);
};
const ask = (p) => p.keyboard.press("Meta+j");
const notes = (page) => page.getByRole("tab", { name: "My notes" }).click();
const live = async (page) => {
  await button(page, /Board preparation/);
  await page.waitForTimeout(800);
};
const unsaved = async (page) => {
  await mock(page, `backend.failNext("save_notes_document", { code: "disk_full", message: "The disk is full.", action: null });`);
  await page.getByRole("textbox", { name: "My notes", exact: true }).click();
  await page.keyboard.press("Meta+ArrowDown");
  await page.keyboard.type(" and more");
  await page.waitForTimeout(700);
};
const damage = (page) => mock(page, `backend.state.pictures.set("p-chart", "data:image/png;base64,AAAA");`);
const settings = (tab) => async (page) => {
  await nav(page, "Settings");
  await page.getByRole("tab", { name: tab }).click();
};
const row = (page, nth) => page.getByRole("listitem").filter({ has: page.locator("time") }).nth(nth);
const then = (...steps) => async (page) => {
  for (const step of steps) await step(page);
};
/** What other apps have on this Mac. */
const foundModels = async (page) => {
  await mock(page, `
    const local = (id, name, purpose, bytes, missing = null) => ({ id, name, app: "Notes", purpose, bytes, missing });
    backend.state.local = { unusableFrom: ["FluidVoice"], models: [
      local("a", "Parakeet v3", "speech_to_text", 668757119),
      local("b", "TitaNet Large", "speaker_diarization", 101405493, { modelId: "pyannote-segmentation-3.0-titanet-large", bytes: 5992913 }),
      local("c", "EmbeddingGemma 300M", "search", 333590944),
    ] };
  `);
  await button(page, "Scan This Mac");
  await page.waitForTimeout(300);
};
const model = (name, tab) => async (page) => {
  await nav(page, "AI Models");
  if (tab) await page.getByRole("tab", { name: tab }).click();
  await button(page, name);
};
/** The microphone of a text, some words in. */
const dictate = (name, wait = 900) => async (page) => {
  await button(page, name);
  await page.waitForTimeout(wait);
};
const more = (page) => button(page, "More actions");
/** The bar that changes the words of the open text. */
const askAi = (page) => button(page, "Transforms");
const polished = async (page) => {
  await askAi(page);
  await button(page, "Polish");
  await page.getByRole("region", { name: "Suggested change" }).getByRole("button", { name: "Apply" }).waitFor();
  await page.waitForTimeout(400);
};
/** Changes the summary a few times, so that there are earlier ones. */
const earlier = async (page) => {
  await page.getByRole("textbox", { name: "Summary", exact: true }).click();
  await page.keyboard.type("Changed. ");
  await page.getByText(/^Edited by you/).waitFor();
  await button(page, "Earlier summaries");
};

/** Reads the last of them in place of the text. */
const readEarlier = async (page) => {
  await earlier(page);
  await page.getByRole("complementary", { name: "Earlier summaries" }).getByRole("listitem").last().getByRole("button").click();
  await page.getByRole("region", { name: /^Summary from/ }).waitFor();
  await page.waitForTimeout(400);
};
/** Written anew, so that hardly anything is the same. */
const rewritten = async (page) => {
  await page.getByRole("textbox", { name: "Summary", exact: true }).click();
  await page.keyboard.press("Meta+a");
  await page.keyboard.type("Only this is left.");
  await page.getByText(/^Edited by you/).waitFor();
  await button(page, "Earlier summaries");
  await page.getByRole("complementary", { name: "Earlier summaries" }).getByRole("listitem").first().getByRole("button").click();
  await page.waitForTimeout(400);
};

/** With nothing in progress only the menu bar leads there. */
const openQueue = (page) => page.evaluate(async () => {
  const { bus } = await import("/tests/ui/mock/bus.ts");
  bus.emit("navigate", "/queue");
});

/** Opens the Assistant beside the page, which gets narrow. */
const beside = async (page) => {
  await page.keyboard.press("Meta+j");
  await page.waitForTimeout(400);
};

/** More than fits: the hidden words of a long talk once made the window taller. */
const longTalk = async (page) => {
  for (let i = 0; i < 4; i += 1) {
    await page.getByRole("textbox", { name: "Ask the Assistant" }).fill("What did I miss?");
    await page.keyboard.press("Enter");
    await page.getByRole("button", { name: "Stop", exact: true }).last().waitFor();
    await page.getByRole("button", { name: "Send" }).waitFor();
  }
};

const trashed = [
  ...["Incident review", "Weekly operations sync"].flatMap((name) => [
    (p) => rowMenu(p, name), (p) => item(p, "Delete"), (p) => button(p, "Delete Meeting"), (p) => p.waitForTimeout(300),
  ]),
  (p) => nav(p, "Trash"),
];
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
  "05-meetings-menu": { act: (p) => rowMenu(p, "Customer interview, Coimbatore branch") },
  "06-meetings-rename": { act: then((p) => rowMenu(p, "Incident review"), (p) => item(p, "Rename")) },
  "07-meetings-delete": { act: then((p) => rowMenu(p, "Incident review"), (p) => item(p, "Delete")) },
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
  "07f-search": { act: async (p) => {
    await p.keyboard.press("Meta+k");
    await p.waitForTimeout(300);
  } },
  "07o-search-found": { act: async (p) => {
    await p.keyboard.press("Meta+k");
    await p.keyboard.type("ri");
    await p.waitForTimeout(400);
  } },
  "07g-folder": { act: async (p) => {
    await nav(p, "Risk committee");
  } },
  "07h-folder-empty": { act: async (p) => {
    await nav(p, "Hiring");
  } },
  "07i-details": { act: then((p) => rowMenu(p, "Weekly operations sync"), (p) => item(p, "Details")) },
  "07j-sidebar-small": { scenario: "live", act: (p) => button(p, "Hide sidebar") },
  "07k-meetings-selected": { act: async (p) => {
    for (const name of ["Weekly operations sync", "Incident review"]) await p.getByRole("checkbox", { name: `Select ${name}` }).click();
  } },
  "07l-meetings-context": { act: (p) => p.getByRole("button", { name: "Incident review", exact: true }).click({ button: "right" }) },
  "07m-preview": { act: (p) => button(p, "Show preview") },
  "07q-calendar": { act: (p) => button(p, "Show calendar") },
  "07r-calendar-events": { scenario: "mac-calendar", act: (p) => button(p, "Show calendar") },
  "07s-calendar-refused": { scenario: "mac-calendar-denied", act: (p) => button(p, "Show calendar") },
  "07t-full-screen": { act: (p) => emit(p, "window-full-screen", true) },
  "07u-full-screen-small-sidebar": { act: then((p) => button(p, "Hide sidebar"), (p) => emit(p, "window-full-screen", true)) },
  "07p-folder-look": { act: async (p) => {
    await p.getByRole("navigation").getByRole("button", { name: "Risk committee", exact: true }).click({ button: "right" });
    await item(p, "Icon and Color…");
  } },
  "07n-folder-rename": { act: async (p) => {
    await p.getByRole("navigation").getByRole("button", { name: "Risk committee", exact: true }).focus();
    await p.keyboard.press("F2");
  } },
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
  "17-import": { act: (p) => dropped(p, 1) },
  "17b-import-options": { act: then((p) => dropped(p, 3), (p) => button(p, "Language and channels")) },
  "20-recording": { scenario: "recording", act: async (p) => {
    await button(p, /Board preparation/);
    await p.waitForTimeout(6000);
  } },
  "21-recording-paused": { scenario: "recording", act: async (p) => {
    await button(p, /Board preparation/);
    await p.waitForTimeout(2500);
    await button(p, "Pause");
  } },
  "21b-recording-muted": { scenario: "recording", act: async (p) => {
    await button(p, /Board preparation/);
    await button(p, "Mute microphone");
    await p.waitForTimeout(1500);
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
  "31b-transcript-context": { act: then(review, (p) => row(p, 1).click({ button: "right" })) },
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
  "37-edit-speakers": { act: then(review, more, (p) => item(p, "Edit speakers")) },
  "38-merge": { act: async (p) => {
    await review(p);
    await more(p);
    await item(p, "Edit speakers");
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
  "54-summary": { scenario: "summary", act: review },
  "54b-summary-outdated": { scenario: "summary-outdated", act: review },
  "54c-summary-rewriting": { scenario: "summary-rewriting", act: review },
  "54d-summary-none": { act: summary },
  "54e-summary-waiting": { scenario: "summary-waiting", act: summary },
  "54f-summary-writing": { scenario: "summary-writing", act: summary },
  "54g-summary-failed": { scenario: "summary-failed", act: summary },
  "54h-summary-no-model": { scenario: "no-summary-model", act: summary },
  "54i-summary-end": { scenario: "summary", act: then(review, (p) => p.getByText(/It can contain mistakes/).scrollIntoViewIfNeeded()) },
  "55-summarise-all": { scenario: "summaries-missing" },
  "55b-summarise-all-running": { scenario: "summaries-running" },
  "56-assistant": { scenario: "assistant-empty", act: then(review, ask) },
  "56b-assistant-changes": { scenario: "assistant-changes", act: then(review, ask, (p) => button(p, "Conversations"), (p) => button(p, "Tidy this meeting")) },
  "56c-assistant-page": { scenario: "assistant", act: then((p) => nav(p, "Ask"), (p) => button(p, "What was decided?")) },
  "58-drop": { act: (p) => emit(p, "files-drag", { kinds: ["audio"], x: 600, y: 300 }) },
  "58b-dropped": { act: then((p) => dropped(p, 14), importing) },
  "58c-dropped-all": { act: then((p) => dropped(p, 14), importing, (p) => button(p, "and 9 more")) },
  "58d-dropped-stopped": { act: then((p) => dropped(p, 6), importing, (p) => button(p, "Stop")) },
  "58e-dropped-failed": { act: then(failImports, (p) => dropped(p, 3)) },
  "58f-dropped-elsewhere": { act: then(review, (p) => dropped(p, 2)) },
  "58g-dropped-empty": { scenario: "empty", act: (p) => dropped(p, 2) },
  "59-notes": { scenario: "notes", act: then(review, notes) },
  "59b-notes-empty": { act: then(review, notes) },
  "59c-notes-picture": { scenario: "notes", act: then(review, notes, (p) => p.locator(".tiptap img").first().dblclick()) },
  "59d-notes-unsaved": { scenario: "notes", act: then(review, notes, unsaved) },
  "59e-notes-damaged": { scenario: "notes", act: then(review, damage, notes) },
  "59f-notes-pending": { act: then(meeting("Quarterly risk committee"), notes) },
  "59g-notes-recording": { scenario: "notes", act: live },
  "59h-notes-recording-empty": { scenario: "live", act: live },
  "59i-notes-recording-sound": { scenario: "recording", act: (p) => button(p, /Board preparation/) },
  "59j-notes-dictating": { scenario: "notes", act: then(review, notes, dictate("Dictate into my notes")) },
  "59k-notes-dictating-empty": { act: then(review, notes, dictate("Dictate into my notes", 180)) },
  "59l-notes-dictating-recording": { scenario: "live", act: then(live, notes, dictate("Dictate into my notes")) },
  "59m-notes-dictated": { act: then(review, notes, dictate("Dictate into my notes", 1600), dictate("Finish dictation", 1500)) },
  "59n-notes-dictating-narrow": { scenario: "notes", act: then(review, notes, beside, dictate("Dictate into my notes")) },
  "59o-summary-dictating": { scenario: "summary", act: then(review, dictate("Dictate into the summary")) },
  "57-ai-summary": { scenario: "summary", act: then(review, askAi) },
  "57b-ai-summary-more": { scenario: "summary", act: then(review, askAi, (p) => button(p, "Other suggestions"), (p) => p.getByRole("textbox", { name: "Follow up or ask a question" }).fill("Make the decisions shorter")) },
  "57c-ai-summary-change": { scenario: "summary", act: then(review, polished) },
  "57d-ai-summary-applied": { scenario: "summary", act: then(review, polished, (p) => button(p, "Apply"), (p) => p.waitForTimeout(500)) },
  "57e-ai-summary-end": { scenario: "summary", act: then(review, askAi, (p) => p.getByRole("tabpanel").evaluate((e) => e.scrollTo(0, 99999))) },
  "57f-ai-notes": { scenario: "notes", act: then(review, notes, askAi) },
  "57g-ai-notes-change": { scenario: "notes", act: then(review, notes, polished) },
  "57h-ai-closed": { scenario: "summary", act: then(review, askAi, (p) => p.keyboard.press("Escape"), (p) => p.waitForTimeout(300)) },
  "57i-ai-dictating": { scenario: "summary", act: then(review, askAi, dictate("Dictate your question")) },
  "57j-ai-no-model": { scenario: "no-summary-model", act: then(review, notes, (p) => p.getByRole("textbox", { name: "My notes", exact: true }).click(), (p) => p.keyboard.type("Call Karthik"), askAi) },
  "56d-assistant-online": { scenario: "assistant-empty", act: then(connectOnline, review, ask) },
  "56e-assistant-model-menu": { scenario: "assistant-empty", act: then(connectOnline, review, ask, (p) => button(p, /^Model: /), (p) => p.waitForTimeout(400)) },
  "57k-ai-beside-assistant": { scenario: "summary", act: then(review, beside, askAi) },
  "57l-notes-formatting": { scenario: "notes", act: then(review, notes, (p) => button(p, "Formatting")) },
  "57m-history": { scenario: "summary", act: then(review, earlier) },
  "57o-history-read": { scenario: "summary", act: then(review, readEarlier) },
  "57p-history-read-plain": { scenario: "summary", act: then(review, rewritten) },
  "57q-history-read-end": { scenario: "summary", act: then(review, readEarlier, (p) => p.getByRole("tabpanel").evaluate((e) => e.scrollTo(0, 99999))) },
  "57n-history-ai": { scenario: "summary", act: then(review, earlier, askAi) },
  "60-queue": { act: (p) => nav(p, /^Transcribing/) },
  "61-queue-empty": { scenario: "empty", act: openQueue },
  "65-trash": { act: then(...trashed) },
  "66-delete-forever": { act: then(...trashed, (p) => button(p, "Empty Trash…")) },
  "70-models": { act: (p) => nav(p, "AI Models") },
  "71-models-offline": { scenario: "offline", act: model(/^Whisper Small/) },
  "72-models-missing-language": { act: model(/^Parakeet/) },
  "73-models-remove": { act: then(model(/^Parakeet v3$/), (p) => button(p, "More actions for Parakeet v3"), (p) => item(p, /^Remove/)) },
  "74-models-downloading": { act: model(/^Whisper Large v3 Turbo/) },
  "75-models-failed": { act: model(/^Whisper Medium/) },
  "76-models-technical": { act: then(model("Whisper Large v3"), (p) => button(p, "Technical details")) },
  "77-models-imported": { act: model(/^Tamil fine-tune/) },
  "78-models-too-big": { act: model(/^Voice XL/) },
  "78b-models-speakers": { act: then((p) => nav(p, "AI Models"), foundModels, (p) => p.getByRole("tab", { name: /^Speakers/ }).click()) },
  "78c-models-search": { act: then((p) => nav(p, "AI Models"), foundModels, (p) => p.getByRole("tab", { name: /^Search/ }).click()) },
  "78d-models-found": { act: then((p) => nav(p, "AI Models"), foundModels) },
  "79-models-none": { scenario: "no-model", act: (p) => nav(p, "AI Models") },
  "79b-models-speaker": { act: model(/^Pyannote/, /^Speakers/) },
  "79c-models-no-speaker": { scenario: "no-speaker-model", act: (p) => nav(p, "AI Models") },
  "79d-models-summaries": { scenario: "no-summary-model", act: then(summary, (p) => button(p, "Open AI Models")) },
  "79e-models-summary-details": { act: model(/^Gemma 4 12B/, /^Summaries/) },
  "80-settings-general": { act: settings("General") },
  "80b-settings-floating": { act: then(settings("Dictation"), (p) => p.getByText("Type into other apps").scrollIntoViewIfNeeded()) },
  "80c-settings-shortcut": { act: then(settings("Dictation"), (p) => button(p, /^Notetaker shortcut/), (p) => p.keyboard.press("m")) },
  "81-settings-recording": { act: then(settings("Recording"), (p) => button(p, "Test Microphones")) },
  "81b-settings-call-denied": { scenario: "call-denied", act: settings("Recording") },
  "81d-settings-calls": { act: then(settings("Recording"), (p) => p.getByRole("switch", { name: "Stop without an answer" }).scrollIntoViewIfNeeded()) },
  "80e-settings-dictation-writing": { act: then(settings("Dictation"), (p) => p.getByText("Emoji and tags").first().scrollIntoViewIfNeeded()) },
  "80f-settings-voice-shortcut": { act: then(settings("Dictation"), (p) => button(p, "Add Shortcut")) },
  "80g-settings-dictation-end": { act: then(settings("Dictation"), (p) => p.getByText("Keep what I dictate").first().scrollIntoViewIfNeeded()) },
  "80h-settings-dictionary-page": { act: settings("Dictionary") },
  "80d-settings-dictionary": { act: then(settings("Dictionary"), (p) => button(p, "Add Word")) },
  "67-call-notice": { act: (p) => emit(p, "call-notice", { id: 1, question: "record", app: "Discord", icon: null, quiet: false, stopsSoon: false }) },
  "81c-settings-after-meeting": { scenario: "no-summary-model", act: then(settings("Recording"), (p) => p.getByRole("switch", { name: "Name meetings automatically" }).scrollIntoViewIfNeeded()) },
  "82-settings-recording-advanced": { act: then(settings("Recording"), (p) => button(p, "Advanced")) },
  "82b-settings-live-unsupported": { scenario: "live-off", act: settings("Recording") },
  "83-settings-privacy": { act: settings("Privacy") },
  "88b-settings-connect-online": { act: settings("AI apps") },
  "88-settings-ai-apps": { act: then(settings("AI apps"), (p) => p.getByRole("switch", { name: "Let AI apps read your meetings" }).click(), (p) => p.waitForTimeout(400)) },
  "84-settings-memory-only": { scenario: "no-model", act: then(settings("Privacy"), (p) => button(p, "Advanced")) },
  "86-settings-disk-missing": { scenario: "disk-missing", act: settings("Storage") },
  "85-settings-storage": { act: settings("Storage") },
  "85b-settings-storage-end": { act: then(settings("Storage"), (p) => p.getByText("Recordings folder").scrollIntoViewIfNeeded()) },
  "85c-settings-storage-empty": { scenario: "empty", act: settings("Storage") },
  "85d-settings-storage-building": { scenario: "index-building", act: then(settings("Storage"), (p) => p.getByRole("switch", { name: "Search by meaning" }).scrollIntoViewIfNeeded()) },
  "85e-settings-storage-no-model": { scenario: "no-search-model", act: then(settings("Storage"), (p) => p.getByRole("switch", { name: "Search by meaning" }).scrollIntoViewIfNeeded()) },
  "85f-settings-storage-delete": { act: then(settings("Storage"), (p) => button(p, "Delete recordings…")) },
  "85g-settings-storage-trash": { act: then(settings("Storage"), (p) => button(p, "Move to Trash: all meetings…"), (p) => button(p, "Move to Trash"), (p) => p.getByText("Moved 12 meetings to the Trash").first().waitFor()) },
  "85h-settings-storage-beside": { act: then(settings("Storage"), beside) },
  "87-settings-delete": { act: async (p) => {
    await settings("Privacy")(p);
    await p.getByRole("combobox", { name: "Delete transcripts" }).click();
    await p.getByRole("option", { name: "After 90 days" }).click();
  } },
  "91-beside-meetings": { act: beside },
  "91b-beside-transcript": { act: then(review, beside) },
  "91c-beside-summary": { scenario: "summary", act: then(summary, beside) },
  "91d-beside-recording": { scenario: "live", act: then((p) => button(p, /Board preparation/), beside) },
  "91i-beside-recording-long": { scenario: "live", act: then((p) => button(p, /Board preparation/), beside, longTalk) },
  "91j-beside-thoughts": { scenario: "notes", act: then(live, (p) => p.getByRole("tab", { name: "My notes" }).click(), beside) },
  "91e-beside-models": { act: then((p) => nav(p, "AI Models"), beside) },
  "91f-beside-settings": { act: then(settings("Recording"), beside) },
  "91g-beside-queue": { act: then(openQueue, beside) },
  "91h-beside-selected": { act: then(beside, (p) => p.getByRole("checkbox", { name: "Select Incident review" }).click()) },
  "92-online-models": { act: summaryModels },
  "92b-online-connect": { act: then(summaryModels, (p) => button(p, "Connect")) },
  "92c-online-connected": { act: then(connectOnline, summaryModels) },
  "92d-online-blocked": { scenario: "offline", act: summaryModels },
  "93-voice": { act: (p) => nav(p, "AI Models") },
  "93b-voice-key": { act: then((p) => nav(p, "AI Models"), (p) => button(p, "Add Key")) },
  "93c-voice-deepgram": { act: then(voice("deepgram"), (p) => nav(p, "AI Models"), (p) => p.waitForTimeout(300)) },
  "93d-voice-ask-codex": { act: then(voice(null), (p) => nav(p, "AI Models"), (p) => p.waitForTimeout(300), (p) => button(p, "Use")) },
  "93e-voice-blocked": { scenario: "offline", act: then(voice("deepgram"), (p) => nav(p, "AI Models"), (p) => p.waitForTimeout(300)) },
  "93f-voice-recording": { scenario: "live", act: then(voice("deepgram"), live) },
  "93g-voice-beside": { act: then((p) => nav(p, "AI Models"), beside) },
  "90-toast": { act: then(model(/^Parakeet v3$/), (p) => button(p, "Use Model")) },
  ...FLOAT_SHOTS,
  ...SMALL_SHOTS,
};
