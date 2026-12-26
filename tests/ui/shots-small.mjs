// The Notetaker and Quick Notes, in windows as large as Rust makes them.
const button = (page, name) => page.getByRole("button", { name }).first().click();
const tab = (name) => (page) => page.getByRole("tab", { name }).click();
const key = (keys) => (page) => page.keyboard.press(keys);
const wait = (ms) => (page) => page.waitForTimeout(ms);
const then = (...steps) => async (page) => {
  for (const step of steps) await step(page);
};
const press = (name) => (page) => button(page, name);
const pick = (name) => (page) => page.getByRole("menuitem", { name }).click();
const right = (name) => (page) => page.getByRole("button", { name, exact: true }).first().click({ button: "right" });

const window = (path, frame, scenario) => (act = () => undefined, more = {}) => ({
  path,
  ready: "main",
  frame,
  scenario,
  act: then(wait(500), act),
  ...more,
});

const readFirst = async (page) => {
  await page.getByRole("complementary", { name: "Earlier versions" }).getByRole("listitem").first().getByRole("button").click();
  await page.getByRole("region", { name: /^Note from/ }).waitFor();
  await page.waitForTimeout(300);
};

const quick = window("quick-notes.html", [500, 420], "quick-notes");
const large = { frame: [900, 700] };
const least = { frame: [400, 320] };
const list = key("Meta+e");
const attach = then(right("Train at 18:40 from platform 6"), pick("Add to a meeting…"), wait(300));

const QUICK = {
  "quick-01-note": quick(),
  "quick-02-first": quick(undefined, { scenario: "empty" }),
  "quick-03-list": quick(list),
  "quick-04-search": quick(then(key("Meta+f"), (p) => p.keyboard.type("contract"), wait(400))),
  "quick-05-no-match": quick(then(key("Meta+f"), (p) => p.keyboard.type("zebra"), wait(400))),
  "quick-06-large": quick(press("Make larger"), large),
  "quick-07-large-list": quick(then(press("Make larger"), list), large),
  "quick-08-menu": quick(right("Vendor call")),
  "quick-09-attach": quick(attach),
  "quick-10-history": quick(press("Earlier versions")),
  "quick-10b-history-large": quick(then(press("Make larger"), press("Earlier versions")), large),
  "quick-10c-history-small-window": quick(press("Earlier versions"), least),
  "quick-10d-history-read": quick(then(press("Earlier versions"), readFirst)),
  "quick-10e-history-read-large": quick(then(press("Make larger"), press("Earlier versions"), readFirst), large),
  "quick-11-deleted": quick(press("Delete note")),
  "quick-12-many": quick(async (p) => {
    for (const words of ["Parking", "Ideas for the offsite", "Numbers from Priya"]) {
      await p.keyboard.press("Meta+n");
      await p.waitForTimeout(300);
      await p.keyboard.type(words);
      await p.waitForTimeout(600);
    }
  }),
  "quick-13-large-text": quick(then(press("Text size"), (p) => p.getByRole("menuitemradio", { name: "Large" }).click())),
  "quick-14-small-window": quick(undefined, least),
  "quick-15-small-window-list": quick(list, least),
  "quick-16-formatting": quick(press("Formatting")),
  "quick-17-dictating": quick(then(press("Dictate into this note"), wait(900))),
};

const taker = window("notetaker.html", [420, 560], "notes");
const smallest = { frame: [360, 420] };
const stop = then(press("Stop Recording"), wait(500));

const NOTETAKER = {
  "taker-01-thoughts": taker(),
  "taker-02-started": taker(undefined, { scenario: "default" }),
  "taker-03-transcript": taker(tab("Transcript")),
  "taker-04-summary": taker(tab("Summary")),
  "taker-05-sound": taker(tab("Transcript"), { scenario: "recording" }),
  "taker-06-warnings": taker(undefined, { scenario: "warnings" }),
  "taker-07-paused": taker(press("Pause")),
  "taker-07b-muted": taker(press("Mute microphone")),
  "taker-08-assistant": taker(then(press("What did I miss?"), wait(1500))),
  "taker-09-denied": taker(undefined, { scenario: "mic-denied" }),
  "taker-10-stopped": taker(stop),
  "taker-11-stopped-transcript": taker(then(stop, tab("Transcript"))),
  "taker-12-stopped-summary": taker(then(stop, tab("Summary"))),
  "taker-13-small-window": taker(undefined, smallest),
  "taker-14-small-transcript": taker(tab("Transcript"), smallest),
  "taker-15-dictating": taker(then(press("Dictate into my notes"), wait(900))),
  "taker-17-ai": taker(press("Transforms")),
  "taker-16-live-waiting": taker(tab("Transcript"), { scenario: "live-starting" }),
};

const review = (page) => button(page, "Vendor onboarding review");
const MAIN = {
  "main-quick-attached": { scenario: "quick-notes", act: then(review, tab("My notes"), wait(400), (p) => p.getByRole("region", { name: "Quick notes" }).scrollIntoViewIfNeeded()) },
  "main-quick-delete": { scenario: "quick-notes", act: then((p) => p.getByRole("checkbox", { name: "Select Vendor onboarding review" }).click(), (p) => p.getByRole("button", { name: /^Delete/ }).click(), wait(300)) },
};

export const SMALL_SHOTS = { ...QUICK, ...NOTETAKER, ...MAIN };
