# The meeting workspace

One page for a meeting, while it is recorded and afterwards. The most room for what was said and written, the least for controls. Follow `docs/design.md` for tokens, components and words.

## Frame

- **Header**, one compact block: back, title (rename in place), date and folder, and on the right icons only. While recording: the microphone control, the Assistant, "…". Afterwards: search, the review button, the Assistant, "…", and on Transcript also copy, and undo when there is something to undo. My notes and Summary have their own Copy below the text. Edit speakers and Version history are in the "…" menu of Transcript.
- **Three tabs, always the same and in this order: My notes, Transcript, Summary.** Each has an icon and a quiet colour of its own (a token per tab, used for the icon and the line under the active tab). The Transcript icon moves gently while words arrive; the Summary icon while a summary is written; both stand still with reduced motion. "My notes" is called "My notes" everywhere a person reads it.
- While recording it opens on Transcript. When a recording stops, the page stays on the same tab, scroll place and layout; nothing jumps. The place is kept as the time of the words at the top (`talk-place.ts`), because the draft and the final transcript differ in height.
- A meeting without a transcript shows the words heard while recording on its Transcript tab (`draft.tsx`), under one quiet line that says what the final version is doing (`draft-status.tsx`): waiting, transcribing with Cancel, or not written, with the reason and Try again. The full-page notice appears only when no such words exist. The wheel on the tab turns only while the meeting is being transcribed, not while it waits.
- **No permanent split.** One icon button at the end of the tab row, "Show side by side" (⌥⌘S), puts My notes beside the open tab from 900 px of page width on. The choice is remembered. Below that width it is not offered. The header, tabs and words then share a wider column (`workspace-frame.tsx`), so their left edge stays the same.
- Summary while recording: one line that it is written after the recording, and a button "Summarise so far" that asks the Assistant (`askAssistant` below).

## Live transcript

- `LiveLine.speaker` is a guess: `you`, `others`, `voice` with a number, or null. Names: You, Others, Speaker 1, Speaker 2. The name's tooltip says "A guess while recording. Speakers are checked after you stop." Nothing says it is certain.
- Lines of the same speaker that follow each other are one group: the name once, the time on hover (and for screen readers), then the text as one soft block. A pause of 20 s or more, or 90 s of one voice, begins a new block of the same group without repeating the name.
- Every speaker has a subtle pastel background from tokens (`--speaker-1` … `--speaker-6`, and one for You), readable in light and dark (WCAG AA for the text). The finished transcript uses the same colours and the same blocks, so before and after look alike. No name and no colour when `speaker` is null: plain paragraphs, as good as today.
- Words still being spoken are muted and become normal when settled. The group being spoken now has a small moving mark beside its name.
- It follows the newest words. When a person scrolls up it stays, and a small round button "Go to the latest" appears.

## Microphone control

One icon button in the header with two tiny level marks inside it: microphone, and computer sound when it is recorded. Tooltip: the full device name, and the language. A click opens the popover that exists (microphone, call and computer sound, language, advanced). Device names appear nowhere else on the page. A problem (disconnected, muted, too loud) turns the button to the warning colour and shows the notes that exist today.

## Bottom bar

One floating row, at most 52 px high, centred, no wide panel behind it:

`[● 2:55  ▂▅▃]  [pause]  [Stop]  [ Ask anything…            What did I miss? ]`

- A small red dot, the time in tabular figures and an indicator of five small bars that follow the sound (grey and still when paused).
- Pause/Resume is an icon with a tooltip and its shortcut. Stop is a compact red button with icon and the word "Stop"; its accessible name stays "Stop Recording".
- The rest of the row is the Assistant's field with one suggestion inside it, "What did I miss?". Sending opens the Assistant's panel with the question; the panel can be expanded to the full page. While the panel is open the field in the bar is not shown twice.
- On a narrow page the field becomes the Assistant's icon. Stop, the time and Pause are always visible, whatever is open and however small the window.
- The tools of My notes stand above the bar, and so does the line being written.
- After the recording the bar goes away with a short fade; there is no bar on a finished meeting.

Shared component rule: the field uses `useAssistant`'s draft and `send` (`src/stores/assistant*.ts`), so there is one conversation. Add `askAssistant(text)` to `src/stores/assistant.ts`: opens the panel for the meeting in view and sends.

The Assistant now answers during a recording: remove the notes saying that it cannot and the disabled state. When this Mac has no room for it the answer says so itself.

## Motion

Tabs and states change with opacity or a move of a few pixels, 150 ms at most, off for reduced motion. No layout animation of the transcript.

## Must stay

Every function that exists: editing, speakers, playback, search, versions, review, warnings, no model, storage only in memory, pause, languages, several microphones, keyboard and screen reader use, `data-ask` and `data-segment-id`, `useReportView`, opening a passage from a source.
