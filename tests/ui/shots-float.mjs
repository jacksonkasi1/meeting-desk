// The floating control in every form, in a window as large as Rust makes it, on
// the backdrop of a light and a dark desktop.
const emit = (page, event, payload) => page.evaluate(async ([name, value]) => {
  const { bus } = await import("/tests/ui/mock/bus.ts");
  bus.emit(name, value);
}, [event, payload]);

const TEXT = "I'll send the revised budget to the team before Friday, and we should ask Priya about the vendor contract";
const LONG = `${TEXT}. She said that the legal review is done, but the second appendix is still missing two signatures`;
const RECORDING = { phase: "recording", elapsedS: 754 };
const shortcuts = [
  { action: "dictate", label: "⌥", problem: null },
  { action: "notetaker", label: "⌥M", problem: null },
  { action: "quick_notes", label: "⌥Q", problem: null },
];

const REST = { bottom: [56, 20], left: [20, 56], right: [20, 56] };
const OPEN = { bottom: [252, 82], left: [252, 130], right: [252, 130] };
const WIDE = [404, 220];

/** `point` is the accessible name of what is pointed at. */
const float = (frame, status, { words, level, point, wait = 700 } = {}) => ({
  path: "float.html",
  ready: "#root > div",
  frame,
  act: async (page) => {
    await page.evaluate(() => {
      const dark = window.matchMedia("(prefers-color-scheme: dark)").matches;
      document.documentElement.style.setProperty("background", dark ? "#101214" : "#e8ecf1", "important");
    });
    await emit(page, "float-status", { form: "rest", place: "bottom", dictation: { phase: "idle" }, recording: null, call: null, shortcuts, ...status });
    await page.waitForTimeout(60);
    if (words) await emit(page, "dictation-words", { id: 1, ...words });
    for (const value of level ?? []) await emit(page, "dictation-level", value);
    if (point) {
      const { x, y, width, height } = await page.getByRole("button", { name: point, exact: true }).boundingBox();
      await emit(page, "float-pointer", { x: x + width / 2, y: y + height / 2 });
    }
    await page.waitForTimeout(wait);
  },
});
const live = (dictation, more, place = "bottom") => float(WIDE, { form: "live", place, dictation: { id: 1, ...dictation } }, more);
const card = (dictation, more, place = "bottom") => float(WIDE, { form: "card", place, dictation: { id: 1, phase: "card", text: TEXT, copied: true, why: null, ...dictation } }, more);
const listening = { phase: "listening", held: false, waitingForModel: false };
const level = [0.2, 0.9, 0.7, 1, 0.5, 0.95, 0.4, 0.9, 0.8, 0.6];

const OFFER = { id: 1, question: "record", app: "Discord", icon: process.env.CALL_ICON ?? null, quiet: false, stopsSoon: false };
const CALL = [340, 52];

const places = (name, make) => Object.fromEntries(["bottom", "left", "right"].map((place) => [`${name}-${place}`, make(place)]));

export const FLOAT_SHOTS = {
  ...places("float-01-rest", (place) => float(REST[place], { place })),
  ...places("float-02-rest-recording", (place) => float(REST[place], { place, recording: RECORDING })),
  ...places("float-03-open", (place) => float(OPEN[place], { form: "open", place })),
  ...places("float-04-open-dictate", (place) => float(OPEN[place], { form: "open", place }, { point: "Dictate" })),
  ...places("float-05-open-notetaker", (place) => float(OPEN[place], { form: "open", place }, { point: "Start Notetaker" })),
  ...places("float-06-open-notes", (place) => float(OPEN[place], { form: "open", place }, { point: "Quick Notes" })),
  ...places("float-08-call", (place) => float(CALL, { form: "call", place, call: OFFER })),
  "float-08b-call-pointed": float(CALL, { form: "call", call: OFFER }, { point: "Start Notetaker" }),
  "float-08c-call-long": float(CALL, { form: "call", call: { ...OFFER, app: "RingCentral" } }),
  "float-08d-call-rest": float(REST.bottom, { call: { ...OFFER, quiet: true } }),
  "float-08e-call-open": float(OPEN.bottom, { form: "open", call: { ...OFFER, quiet: true } }, { point: "Record Discord call" }),
  "float-07-open-recording": float(OPEN.bottom, { form: "open", recording: RECORDING }, { point: "Open Notetaker, 12:34" }),
  "float-07b-open-paused": float(OPEN.bottom, { form: "open", recording: { ...RECORDING, phase: "paused" } }, { point: "Open Notetaker, Paused" }),
  "float-10-starting": live({ phase: "starting" }),
  "float-11-listening": live(listening, { level }),
  "float-11b-listening-pointed": live(listening, { level, point: "Finish dictation" }),
  "float-12-getting-ready": live({ ...listening, waitingForModel: true }, { level, wait: 2700 }),
  "float-13-words-short": live(listening, { level, words: { settled: "", partial: "I'll send the" } }),
  ...places("float-14-words", (place) => live(listening, { level, words: { settled: TEXT, partial: "before the" } }, place)),
  "float-15-words-long": live(listening, { level, words: { settled: LONG, partial: "and the date" }, point: "Cancel dictation" }),
  "float-16-finishing": live({ phase: "finishing" }),
  "float-17-finishing-words": live({ phase: "finishing" }, { words: { settled: TEXT, partial: "" } }),
  ...places("float-18-busy", (place) => float(WIDE, { form: "busy", place, dictation: { phase: "finishing", id: 1 } })),
  ...places("float-19-learn", (place) => float(WIDE, { form: "learn", place, learn: { word: "Karthik", added: false } })),
  "float-19b-learn-pointed": float(WIDE, { form: "learn", learn: { word: "Karthik", added: false } }, { point: "Add" }),
  "float-19c-learn-added": float(WIDE, { form: "learn", learn: { word: "Karthik", added: true } }),
  "float-19d-learn-long": float(WIDE, { form: "learn", learn: { word: "Venkataramanan-Subramaniam-Krishnamurthy", added: false } }),
  "float-19e-rewrite": float(WIDE, { form: "live", rewrites: true, dictation: { id: 1, ...listening } }, { level }),
  "float-19f-rewrite-words": float(WIDE, { form: "live", rewrites: true, dictation: { id: 1, ...listening } }, { level, words: { settled: "make this shorter and", partial: "more friendly" } }),
  ...places("float-20-card-moved", (place) => card({ why: "moved_away" }, { point: "Paste" }, place)),
  "float-21-card-permission": card({ why: "no_permission" }),
  "float-22-card-update": card({ why: "update_took_permission" }),
  "float-23-card-password": card({ why: "password_field", copied: false }),
  "float-24-card-long": card({ why: "interrupted", text: `${LONG}. ${LONG}.` }),
  "float-30-failed-microphone": float(WIDE, { form: "card", dictation: { phase: "failed", id: 1, error: { code: "microphone", message: "Meeting Desk may not use the microphone.", action: null }, help: "allow_microphone" } }),
  "float-31-failed-model": float(WIDE, { form: "card", dictation: { phase: "failed", id: 1, error: { code: "model", message: "Add a speech model to dictate.", action: null }, help: "choose_model" } }),
  "float-32-failed": float(WIDE, { form: "card", dictation: { phase: "failed", id: 1, error: { code: "internal", message: "The microphone was disconnected.", action: null }, help: null } }),
  "float-40-dragged": float([48, 48], { form: "dragged" }),
};
