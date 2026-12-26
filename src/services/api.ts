import { invoke } from "@tauri-apps/api/core";
import { listenHere } from "@/services/listen";
import type {
  AiAppsAccess,
  AiAppsInfo,
  AppError,
  AssistantAsk,
  AssistantChange,
  AssistantWriting,
  CalendarEvent,
  CallNotice,
  ChangeState,
  Cleaned,
  Conversation,
  ConversationInfo,
  Dictation,
  DictationTimes,
  DictionaryWord,
  Dragged,
  Dropped,
  Folder,
  FolderColor,
  FolderIcon,
  InputDevice,
  Job,
  LiveTranscript,
  LocalModels,
  Meeting,
  MeetingListItem,
  MeetingOverview,
  MeetingQuery,
  MeetingSummary,
  MicPermission,
  ModelInfo,
  NoteFile,
  NotesDocument,
  NotesUndo,
  OnlineApp,
  OnlineAppInfo,
  OnlineModel,
  Playback,
  RecordingStatus,
  RunningApp,
  Settings,
  StorageKind,
  StorageReport,
  SummaryBacklog,
  SummaryContent,
  SummaryDocument,
  SummarySaved,
  SystemInfo,
  TrackLevel,
  TrackSource,
  Transcript,
  TranscriptVersion,
  TranscriptVersionInfo,
  TrashedMeeting,
  VoiceService,
  VoiceServiceInfo,
} from "@/types";

/** Commands reject with AppError; anything else is a fault in the bridge. */
export function toAppError(value: unknown): AppError {
  if (typeof value === "object" && value !== null && "code" in value && "message" in value) {
    const error = value as AppError;
    return { code: error.code, message: error.message, action: error.action ?? null };
  }
  return {
    code: "internal",
    message: "Meeting Desk could not complete that action.",
    action: "Try again. If it keeps happening, quit and reopen Meeting Desk.",
  };
}

export async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (cause) {
    throw toAppError(cause);
  }
}

export const api = {
  // Meetings
  listMeetings: (query: MeetingQuery) => call<MeetingListItem[]>("list_meetings", { query }),
  renameMeeting: (id: string, title: string) => call<unknown>("rename_meeting", { id, title }),
  /** Not deleted yet: it can be restored for 30 days. */
  trashMeeting: (id: string) => call<unknown>("trash_meeting", { id }),
  listTrash: () => call<TrashedMeeting[]>("list_trash"),
  restoreMeeting: (id: string) => call<Meeting>("restore_meeting", { id }),
  /** Deletes these for good, if they are in the Trash. */
  deleteTrashed: (ids: string[]) => call<unknown>("delete_trashed", { ids }),
  /** Deletes a file that was just added, for good. False if it is being transcribed already. */
  takeBackImport: (id: string) => call<boolean>("take_back_import", { id }),
  finishReview: (id: string) => call<Meeting>("finish_review", { id }),

  meetingOverview: (id: string) => call<MeetingOverview>("meeting_overview", { id }),
  revealMeetingAudio: (id: string) => call<unknown>("reveal_meeting_audio", { id }),

  // Folders
  listFolders: () => call<Folder[]>("list_folders"),
  createFolder: (name: string) => call<Folder>("create_folder", { name }),
  renameFolder: (id: string, name: string) => call<unknown>("rename_folder", { id, name }),
  setFolderLook: (id: string, icon: FolderIcon, color: FolderColor) =>
    call<unknown>("set_folder_look", { id, icon, color }),
  deleteFolder: (id: string) => call<unknown>("delete_folder", { id }),
  setMeetingFolder: (meetingId: string, folderId: string | null) =>
    call<unknown>("set_meeting_folder", { meetingId, folderId }),

  // Recording
  listInputDevices: () => call<InputDevice[]>("list_input_devices"),
  micPermission: () => call<MicPermission>("mic_permission"),
  requestMicPermission: () => call<MicPermission>("request_mic_permission"),
  openMicSettings: () => call<unknown>("open_mic_settings"),
  /** Whether what the Mac plays may be recorded: the other people on a call. */
  computerSoundPermission: () => call<MicPermission>("computer_sound_permission"),
  requestComputerSoundPermission: () => call<MicPermission>("request_computer_sound_permission"),
  openComputerSoundSettings: () => call<unknown>("open_computer_sound_settings"),
  startMicTest: (sources: TrackSource[]) => call<unknown>("start_mic_test", { sources }),
  micTestLevels: () => call<TrackLevel[]>("mic_test_levels"),
  stopMicTest: () => call<unknown>("stop_mic_test"),
  startRecording: (title: string, sources: TrackSource[], language: string | null) =>
    call<RecordingStatus>("start_recording", { title, sources, language }),
  /** Records a finished meeting further, in the same meeting. */
  recordMore: (meetingId: string, sources: TrackSource[]) =>
    call<RecordingStatus>("record_more", { meetingId, sources }),
  /** Null detects the language. */
  setRecordingLanguage: (language: string | null) =>
    call<RecordingStatus>("set_recording_language", { language }),
  setRecordingSources: (sources: TrackSource[]) =>
    call<RecordingStatus>("set_recording_sources", { sources }),
  pauseRecording: () => call<unknown>("pause_recording"),
  resumeRecording: () => call<unknown>("resume_recording"),
  /** Records silence in place of the microphones. What the Mac plays is recorded as before. */
  setRecordingMuted: (muted: boolean) => call<RecordingStatus>("set_recording_muted", { muted }),
  stopRecording: () => call<Meeting>("stop_recording"),
  /** Null when there is none. Kept in memory until the final transcript is saved. */
  liveTranscript: (meetingId: string) =>
    call<LiveTranscript | null>("live_transcript", { meetingId }),
  callNotice: () => call<CallNotice | null>("call_notice"),
  answerCallNotice: (id: number, yes: boolean) => call<unknown>("answer_call_notice", { id, yes }),
  earlyNotices: () => call<AppError[]>("early_notices"),
  recordingStatus: () => call<RecordingStatus | null>("recording_status"),
  // The Calendar of this Mac
  /** Whether macOS lets the app read it. Never asks. */
  calendarPermission: () => call<MicPermission>("calendar_permission"),
  requestCalendarPermission: () => call<MicPermission>("request_calendar_permission"),
  openCalendarSettings: () => call<unknown>("open_calendar_settings"),
  /** The events between two moments of one day. Refused unless it is turned on in Settings. */
  calendarEvents: (fromMs: number, toMs: number) => call<CalendarEvent[]>("calendar_events", { fromMs, toMs }),

  /** Whether the main window fills the screen, where the buttons of the window are away. */
  windowFullScreen: () => call<boolean>("window_full_screen"),

  // Import
  pickAudioFiles: () => call<string[]>("pick_audio_files"),
  importAudio: (path: string, language: string | null, separateChannels: boolean) =>
    call<Meeting>("import_audio", { path, language, separateChannels }),

  // Transcript
  getTranscript: (meetingId: string) => call<Transcript>("get_transcript", { meetingId }),
  editSegment: (id: string, text: string) => call<Transcript>("edit_segment", { id, text }),
  reassignSegment: (id: string, speakerId: string | null) =>
    call<Transcript>("reassign_segment", { id, speakerId }),
  reassignToNewSpeaker: (id: string, name: string) =>
    call<Transcript>("reassign_to_new_speaker", { id, name }),
  setSegmentFlag: (id: string, flagged: boolean) =>
    call<Transcript>("set_segment_flag", { id, flagged }),
  renameSpeaker: (id: string, name: string) => call<Transcript>("rename_speaker", { id, name }),
  mergeSpeakers: (fromId: string, intoId: string) =>
    call<Transcript>("merge_speakers", { fromId, intoId }),
  undoEdit: (meetingId: string) => call<Transcript>("undo_edit", { meetingId }),
  listTranscriptVersions: (meetingId: string) =>
    call<TranscriptVersionInfo[]>("list_transcript_versions", { meetingId }),
  getTranscriptVersion: (meetingId: string, versionId: string) =>
    call<TranscriptVersion>("get_transcript_version", { meetingId, versionId }),
  restoreTranscriptVersion: (meetingId: string, versionId: string) =>
    call<Transcript>("restore_transcript_version", { meetingId, versionId }),

  // Listening again
  playMeeting: (meetingId: string, fromMs: number, speed: number) =>
    call<Playback>("play_meeting", { meetingId, fromMs: Math.round(fromMs), speed }),
  playSegment: (id: string, speed: number) => call<Playback>("play_segment", { id, speed }),
  pausePlayback: () => call<unknown>("pause_playback"),
  setPlaybackSpeed: (speed: number) => call<unknown>("set_playback_speed", { speed }),
  playbackState: () => call<Playback | null>("playback_state"),
  stopPlayback: () => call<unknown>("stop_playback"),
  /** Erases the recording for good. The words stay. */
  deleteMeetingAudio: (meetingId: string) => call<unknown>("delete_meeting_audio", { meetingId }),

  // Summaries
  getSummary: (meetingId: string) => call<MeetingSummary>("get_summary", { meetingId }),
  summarizeMeeting: (meetingId: string) => call<unknown>("summarize_meeting", { meetingId }),
  cancelSummary: (meetingId: string) => call<unknown>("cancel_summary", { meetingId }),
  /** The summary as a text that a person can change. */
  getSummaryDocument: (meetingId: string) => call<SummaryDocument>("get_summary_document", { meetingId }),
  /** `revision` is that of the text the person saw. */
  saveSummaryDocument: (meetingId: string, doc: unknown, revision: number) =>
    call<SummarySaved>("save_summary_document", { meetingId, doc, revision }),
  /** All that an earlier one says. Changes nothing. */
  getSummaryVersion: (meetingId: string, id: number) => call<unknown>("summary_version", { meetingId, id }),
  restoreSummaryVersion: (meetingId: string, id: number) =>
    call<SummaryDocument>("restore_summary_version", { meetingId, id }),
  /** The document a proposed change would leave. Changes nothing. */
  previewSummary: (meetingId: string, after: SummaryContent) =>
    call<unknown>("preview_summary", { meetingId, after }),
  summaryBacklog: () => call<SummaryBacklog>("summary_backlog"),
  /** Those that never had one. They come after everything else. */
  summarizeAll: () => call<unknown>("summarize_all"),
  cancelSummarizeAll: () => call<unknown>("cancel_summarize_all"),

  // Notes
  /** `data` is base64. The picture is part of the notes once they are saved with it. */
  addNotePicture: (meetingId: string, data: string) =>
    call<NoteFile>("add_note_picture", { meetingId, data }),
  /** A data URL. */
  notePicture: (meetingId: string, id: string) =>
    call<string>("note_picture", { meetingId, id }),
  getNotesDocument: (meetingId: string) =>
    call<NotesDocument>("get_notes_document", { meetingId }),
  saveNotesDocument: (meetingId: string, doc: unknown) =>
    call<unknown>("save_notes_document", { meetingId, doc }),
  /** Paths that were dropped on the window or chosen in a panel. */
  addNoteFile: (meetingId: string, path: string) =>
    call<NoteFile>("add_note_file", { meetingId, path }),
  pickNoteFiles: () => call<string[]>("pick_note_files"),
  /** Asks where to save a copy of an attached file. */
  saveNoteFile: (meetingId: string, id: string) =>
    call<unknown>("save_note_file", { meetingId, id }),
  openLink: (url: string) => call<unknown>("open_link", { url }),

  // Assistant
  listConversations: () => call<ConversationInfo[]>("list_conversations"),
  getConversation: (id: string) => call<Conversation>("get_conversation", { id }),
  /** Returns at once, with the question and a place for the answer. */
  askAssistant: (ask: AssistantAsk) => call<Conversation>("ask_assistant", { ask }),
  /** Answers again, in the place of an answer that failed or was stopped. */
  retryAssistant: (messageId: string) => call<Conversation>("retry_assistant", { messageId }),
  stopAssistant: (conversationId: string) => call<unknown>("stop_assistant", { conversationId }),
  renameConversation: (id: string, title: string) =>
    call<unknown>("rename_conversation", { id, title }),
  deleteConversation: (id: string) => call<unknown>("delete_conversation", { id }),
  /** `skip` holds positions in a library plan that a person does not want. */
  applyAssistantChange: (messageId: string, changeId: string, skip: number[] = []) =>
    call<AssistantChange>("apply_assistant_change", { messageId, changeId, skip }),
  undoAssistantChange: (messageId: string, changeId: string) =>
    call<AssistantChange>("undo_assistant_change", { messageId, changeId }),
  rejectAssistantChange: (messageId: string, changeId: string) =>
    call<AssistantChange>("reject_assistant_change", { messageId, changeId }),
  /** For what the window does itself. `notes` is what undoing it needs. */
  settleAssistantChange: (
    messageId: string,
    changeId: string,
    state: ChangeState,
    notes: NotesUndo | null = null,
  ) => call<AssistantChange>("settle_assistant_change", { messageId, changeId, state, notes }),
  notesChangeUndo: (messageId: string, changeId: string) =>
    call<NotesUndo>("notes_change_undo", { messageId, changeId }),

  // Queue
  listJobs: () => call<Job[]>("list_jobs"),
  cancelJob: (id: string) => call<unknown>("cancel_job", { id }),
  retryJob: (id: string) => call<unknown>("retry_job", { id }),
  transcribeAgain: (meetingId: string) => call<unknown>("transcribe_again", { meetingId }),

  // Models
  listModels: () => call<ModelInfo[]>("list_models"),
  downloadModel: (id: string) => call<unknown>("download_model", { id }),
  cancelDownload: (id: string) => call<unknown>("cancel_download", { id }),
  importModel: () => call<ModelInfo | null>("import_model"),
  localModels: () => call<LocalModels>("local_models"),
  useLocalModel: (id: string) => call<ModelInfo>("use_local_model", { id }),
  revealModel: (id: string) => call<unknown>("reveal_model", { id }),
  verifyModel: (id: string) => call<unknown>("verify_model", { id }),
  activateModel: (id: string) => call<unknown>("activate_model", { id }),
  unloadModel: (id: string) => call<unknown>("unload_model", { id }),
  removeModel: (id: string) => call<unknown>("remove_model", { id }),

  // Online models, through AI apps the person is signed in to
  /** Always all of them. It asks the apps themselves, which takes some seconds. */
  onlineApps: () => call<OnlineAppInfo[]>("online_apps"),
  /** Pictures of the apps that are on this Mac. */
  onlineAppIcons: () => call<Partial<Record<OnlineApp, string>>>("online_app_icons"),
  /** Its first model answers from then on. Rejects if the app is not ready. Ask the person first. */
  connectOnlineApp: (app: OnlineApp) => call<Settings>("connect_online_app", { app }),
  disconnectOnlineApp: (app: OnlineApp) => call<Settings>("disconnect_online_app", { app }),
  /** Null is the model on this Mac. */
  chooseOnlineModel: (model: OnlineModel | null) => call<Settings>("choose_online_model", { model }),
  setOnlineSummaries: (on: boolean) => call<Settings>("set_online_summaries", { on }),
  setOnlinePictures: (on: boolean) => call<Settings>("set_online_pictures", { on }),
  /** Opens the app or its sign-in page, so that the person can sign in. */
  openOnlineApp: (app: OnlineApp) => call<unknown>("open_online_app", { app }),

  // Who turns speech into words. A key goes in and never comes back.
  voiceServices: () => call<VoiceServiceInfo[]>("voice_services"),
  /** Null is this Mac. Ask the person first: sound is sent from then on. */
  chooseVoiceService: (service: VoiceService | null) => call<Settings>("choose_voice_service", { service }),
  /** Asks the service whether the key works. Rejects, and saves nothing, if not. */
  saveVoiceKey: (service: VoiceService, key: string) => call<unknown>("save_voice_key", { service, key }),
  removeVoiceKey: (service: VoiceService) => call<Settings>("remove_voice_key", { service }),

  // Settings
  getSettings: () => call<Settings>("get_settings"),
  updateSettings: (settings: Settings) => call<Settings>("update_settings", { settings }),
  systemInfo: () => call<SystemInfo>("system_info"),
  aiAppsInfo: () => call<AiAppsInfo>("ai_apps_info"),
  /** Not part of `updateSettings`, which leaves it as it is. */
  setAiAppsAccess: (access: AiAppsAccess) => call<Settings>("set_ai_apps_access", { access }),
  /** The newest first, or those with `query` in them. */
  dictationTimes: () => call<DictationTimes[]>("dictation_times"),
  listDictations: (query?: string) => call<Dictation[]>("list_dictations", { query: query ?? null }),
  deleteDictation: (id: number) => call<null>("delete_dictation", { id }),
  clearDictations: () => call<null>("clear_dictations"),
  runningApps: () => call<RunningApp[]>("running_apps"),
  /** The one word that was corrected, if it is worth keeping. */
  correctedWord: (before: string, after: string) =>
    call<DictionaryWord | null>("corrected_word", { before, after }),
  chooseStorageFolder: () => call<Settings | null>("choose_storage_folder"),
  storageReport: () => call<StorageReport>("storage_report"),
  /** Cleans all of one kind. Ask the person first. */
  cleanStorage: (kind: StorageKind) => call<Cleaned>("clean_storage", { kind }),
};

export interface AppEvents {
  "meetings-changed": null;
  "jobs-changed": null;
  "models-changed": null;
  "settings-changed": null;
  /** An AI app has connected, given its name or gone. */
  "ai-apps-changed": null;
  "summaries-changed": null;
  /** At most every few seconds while the index grows. */
  "search-index-changed": null;
  /** The id of a conversation in which something other than text changed. */
  "assistant-changed": string;
  "assistant-writing": AssistantWriting;
  /** Null once they have left the window. */
  "files-drag": Dragged | null;
  "files-dropped": Dropped;
  "recording-status": RecordingStatus | null;
  /** `lines` holds only the changes; see `mergeLines`. */
  "live-transcript": LiveTranscript;
  notice: AppError;
  /** Null once it is answered or no longer asked. */
  "call-notice": CallNotice | null;
  navigate: string;
  "quick-notes-changed": null;
  /** One was kept or deleted. */
  "dictations-changed": null;
  /** To a small window: it is shown, for the first time or again. */
  "window-opened": null;
  /** To a small window: it was hidden, and its page ends later. */
  "window-closed": null;
  /** How far the sound of a meeting is, or null when none is loaded any more. */
  playback: Playback | null;
  /** `window` may write the text `key` from now on. */
  "notes-claimed": { key: string; window: string };
  /** The key of a text that no window holds any more, or that is handed over. */
  "notes-released": string;
  /** The main window fills the screen, or no longer does. */
  "window-full-screen": boolean;
}

export type ChangeEvent =
  | "meetings-changed"
  | "jobs-changed"
  | "models-changed"
  | "settings-changed"
  | "ai-apps-changed"
  | "summaries-changed"
  | "search-index-changed"
  | "quick-notes-changed"
  | "dictations-changed";

/** Subscribes to a backend event and returns a synchronous unsubscribe. */
export const on = <K extends keyof AppEvents>(event: K, handler: (payload: AppEvents[K]) => void): (() => void) =>
  listenHere(event, handler);
