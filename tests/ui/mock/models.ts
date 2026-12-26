import type { ModelDescriptor, ModelInfo, ModelPurpose, ModelStatus, Settings, SystemInfo } from "@/types";

const GB = 1_000_000_000;
const GIB = 1024 ** 3;

function model(
  id: string,
  name: string,
  purpose: ModelPurpose,
  status: ModelStatus,
  size: number,
  memory: number,
  rest: Partial<Omit<ModelInfo, "descriptor">> & { descriptor?: Partial<ModelDescriptor> } = {},
): ModelInfo {
  const { descriptor, ...info } = rest;
  return {
    descriptor: {
      id,
      name,
      version: "1.0",
      purpose,
      runtime: purpose === "speech_to_text" ? "whisper.cpp" : "sherpa-onnx",
      languages: purpose === "speech_to_text" ? ["multilingual"] : [],
      platforms: ["macos-arm64"],
      memoryBytes: memory,
      gpu: true,
      wordTimestamps: true,
      license: "MIT",
      files: [{ name: `${id}.bin`, url: "", sha256: "", bytes: size }],
      bundled: false,
      recommended: false,
      maker: "OpenAI",
      summary: "",
      speed: null,
      accuracy: {},
      live: false,
      phraseByPhrase: false,
      ...descriptor,
    },
    status,
    active: false,
    loaded: false,
    unverified: false,
    diskBytes: status.kind === "installed" || status.kind === "verifying" ? size : 0,
    ...info,
  };
}

const scores = (en: number, hi?: number, ta?: number) => ({ en, ...(hi && { hi }), ...(ta && { ta }) });

// The scores are invented for the interface; only the backend's are measured.
export const makeModels = (): ModelInfo[] => [
  model("whisper-large-v3", "Whisper Large v3", "speech_to_text", { kind: "installed" }, 3.1 * GB, 4.5 * GIB, {
    active: true,
    loaded: true,
    descriptor: { version: "large-v3", recommended: true, speed: 55, accuracy: scores(97, 86, 78), summary: "The best choice for meetings that mix English, Hindi and Tamil." },
  }),
  model("whisper-large-v3-q5", "Whisper Large v3 (compact)", "speech_to_text", { kind: "notInstalled" }, 1.08 * GB, 2.5 * GIB, {
    descriptor: { version: "large-v3 q5_0", speed: 60, accuracy: scores(96, 85, 77), summary: "Nearly as accurate as the full version, and takes a third of the space." },
  }),
  model("whisper-large-v3-turbo", "Whisper Large v3 Turbo", "speech_to_text", { kind: "downloading", receivedBytes: 0.62 * GB, totalBytes: 1.62 * GB }, 1.62 * GB, 2.5 * GIB, {
    descriptor: { version: "large-v3-turbo", speed: 85, accuracy: scores(96, 82, 71), live: true, summary: "Much faster, and a little less accurate in Hindi and Tamil." },
  }),
  model("whisper-medium", "Whisper Medium", "speech_to_text", { kind: "failed", message: "The downloaded file is damaged. Download it again." }, 1.53 * GB, 2.6 * GIB, {
    descriptor: { version: "medium", speed: 70, accuracy: scores(94, 70, 58), summary: "For older Macs with less memory." },
  }),
  model("whisper-small", "Whisper Small", "speech_to_text", { kind: "notInstalled" }, 0.488 * GB, 1 * GIB, {
    descriptor: { version: "small", speed: 92, accuracy: scores(91, 52), live: true, summary: "Quick and small. Good enough for clear English." },
  }),
  model("parakeet", "Parakeet v3", "speech_to_text", { kind: "installed" }, 0.64 * GB, 1.2 * GIB, {
    descriptor: { version: "0.6b-v3", maker: "NVIDIA", runtime: "sherpa-onnx", license: "CC BY 4.0", languages: ["bg", "cs", "da", "de", "en", "es", "fr", "it", "nl", "pl"], speed: 99, accuracy: scores(98), live: true, summary: "The fastest choice when everyone speaks English or another European language." },
  }),
  model("qwen-asr", "Qwen3 ASR 1.7B", "speech_to_text", { kind: "notInstalled" }, 3.4 * GB, 14 * GIB, {
    descriptor: { version: "1.7b", maker: "Alibaba", languages: ["en", "hi", "zh", "ja"], speed: 40, accuracy: scores(98, 88), summary: "Very accurate, but slow and needs a lot of memory." },
  }),
  model("voice-xl", "Voice XL", "speech_to_text", { kind: "notInstalled" }, 18.2 * GB, 40 * GIB, {
    descriptor: { version: "24b", maker: "Mistral", languages: ["en", "hi"], speed: 12, accuracy: scores(98, 87), summary: "Made for large desktop Macs." },
  }),
  model("local-tamil", "Tamil fine-tune", "speech_to_text", { kind: "installed" }, 1.5 * GB, 2.6 * GIB, {
    unverified: true,
    descriptor: { version: "Imported", maker: "", languages: ["ta", "en"], license: "Unknown" },
  }),
  model("pyannote-segmentation-3.0-wespeaker", "Pyannote 3.0 with WeSpeaker", "speaker_diarization", { kind: "installed" }, 0.032 * GB, 0.4 * GIB, {
    active: true,
    descriptor: { version: "3.0", maker: "Pyannote and WeSpeaker", license: "MIT, CC BY 4.0", recommended: true, summary: "Works out who is speaking, in any language." },
  }),
  model("pyannote-segmentation-3.0-titanet-large", "TitaNet Large", "speaker_diarization", { kind: "notInstalled" }, 0.107 * GB, 1 * GIB, {
    descriptor: { version: "3.0", maker: "Pyannote and NVIDIA", license: "MIT, CC BY 4.0", summary: "Another way to tell speakers apart. Not yet compared on real meetings." },
  }),
  // Sizes are invented too.
  model("gemma-4-4b", "Gemma 4 4B", "summary", { kind: "notInstalled" }, 2.9 * GB, 4 * GIB, {
    descriptor: { version: "4b", maker: "Google", runtime: "llama.cpp", license: "Apache 2.0", recommended: true, summary: "Small and quick, for Macs with less memory." },
  }),
  model("qwen-4-32b", "Qwen 4 32B", "summary", { kind: "notInstalled" }, 19.8 * GB, 24 * GIB, {
    descriptor: { version: "32b", maker: "Alibaba", runtime: "llama.cpp", license: "Apache 2.0", summary: "The most careful writer, for Macs with a lot of memory." },
  }),
  model("ministral-8b", "Ministral 8B", "summary", { kind: "installed" }, 5.2 * GB, 7 * GIB, {
    descriptor: { version: "8b", maker: "Mistral", runtime: "llama.cpp", license: "Apache 2.0", summary: "Short, plain summaries, mostly for European languages." },
  }),
  model("gemma-4-12b", "Gemma 4 12B", "summary", { kind: "installed" }, 7.6 * GB, 10 * GIB, {
    active: true,
    descriptor: { version: "12b", maker: "Google", runtime: "llama.cpp", license: "Apache 2.0", recommended: true, summary: "Writes well in English, Hindi and Tamil." },
  }),
  model("embeddinggemma-300m", "EmbeddingGemma 300M", "search", { kind: "installed" }, 0.334 * GB, 1.7 * GIB, {
    active: true,
    descriptor: { version: "300M", maker: "Google", runtime: "llama.cpp", license: "Gemma Terms of Use (Google)", languages: ["multilingual"], recommended: true, summary: "Finds what was said by its meaning, in more than 100 languages." },
  }),
  model("silero-vad", "Silero VAD", "voice_activity", { kind: "installed" }, 0.002 * GB, 0.05 * GIB, {
    active: true,
    descriptor: { bundled: true },
  }),
];

export const makeSettings = (): Settings => ({
  appearance: "system",
  startAtLogin: false,
  closeToMenuBar: true,
  defaultLanguage: null,
  candidateLanguages: ["en", "hi", "ta"],
  sources: [{ deviceId: "builtin", separateChannels: false, participant: null }],
  computerSound: true,
  speechModel: "whisper-large-v3",
  speakerModel: "pyannote-segmentation-3.0-wespeaker",
  summaryModel: "gemma-4-12b",
  searchModel: "embeddinggemma-300m",
  searchByMeaning: true,
  autoSummary: true,
  autoTitle: true,
  hardwareAcceleration: true,
  idleUnloadSeconds: 60,
  processWhileRecording: true,
  liveTranscript: true,
  maxConcurrentJobs: 1,
  retention: "after_review",
  recovery: "recoverable",
  transcriptRetentionDays: null,
  blockNetwork: false,
  online: { connected: [], assistant: null, summaries: false, pictures: false, rewrites: false, voice: null },
  storagePath: null,
  floating: {
    show: true,
    liveWords: true,
    place: "bottom",
    dictate: { kind: "modifier", key: "option" },
    notetaker: { kind: "keys", modifiers: ["option"], code: 46 },
    quickNotes: { kind: "keys", modifiers: ["option"], code: 12 },
    pasteLast: { kind: "keys", modifiers: ["option"], code: 9 },
    pasteLastGiven: true,
    rewrite: null,
    improve: { kind: "keys", modifiers: ["option"], code: 15 },
    accessibilityWasAllowed: false,
    notetakerOnTop: false,
    sounds: true,
    hush: true,
  },
  writing: { format: true, fixGrammar: true, rewrite: true, style: "polished", ownStyle: "", symbols: true, sendByVoice: false, autoSend: false, appStyles: [] },
  dictionary: [],
  voiceShortcuts: [],
  learnWords: true,
  writingMemory: { on: false, dictation: false, prompt: "", notes: [] },
  typingCheck: { on: false, grammar: true, words: [] },
  matchSimilarWords: false,
  dictationHistory: true,
  callReminders: { offer: true, askToStop: true, stopUnasked: false },
  macCalendar: false,
  aiApps: { read: false, change: false },
});

export const makeSystemInfo = (): SystemInfo => ({
  appVersion: "0.1.0",
  chip: "Apple M3 Pro",
  memoryBytes: 36 * GIB,
  recommendedSpeechModel: "Whisper Large v3",
  liveTranscriptSupported: true,
  storagePath: "~/Library/Application Support/Meeting Desk",
  storageAvailable: true,
  freeBytes: 212 * GB,
  audioBytes: 1.24 * GB,
  modelBytes: 4.63 * GB,
  databaseBytes: 0.018 * GB,
});
