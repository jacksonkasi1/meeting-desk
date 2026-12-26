# Meeting Desk

A macOS app that records meetings, writes down what was said and labels who spoke. All of this happens on your Mac, unless you choose an online model or voice service yourself. Recordings are encrypted before they are saved. The app uses the internet only to download AI models and for what you connect, and you can block both in Settings.

![The list of meetings](docs/screenshots/meetings.png)

| While you record | Ask about a meeting |
|---|---|
| ![A recording with live words](docs/screenshots/recording.png) | ![The Assistant beside a transcript](docs/screenshots/assistant.png) |

The names and words in these pictures are made up.

## What you need

- A Mac with Apple Silicon and macOS 14.2 or later.
- Free disk space for the models. Each model's size is shown before you download it.
- 16 GB of memory or more to see words while you record. Other Macs make the transcript after the meeting.

## Install

1. Download the `.dmg` file of the [latest release](https://github.com/jacksonkasi1/meeting-desk/releases/latest).
2. Quit Meeting Desk if it is running.
3. Open the file and drag **Meeting Desk** to Applications. Choose **Replace** when updating. Your meetings and models are kept.
4. The app is not signed with an Apple Developer ID yet, so macOS may refuse to open it the first time. If you trust this copy, open **System Settings**, **Privacy & Security**, and choose **Open Anyway**.
5. macOS may ask for your Mac password so that Meeting Desk can use its own encryption keys in the Keychain. Check that the request names Meeting Desk, then choose **Always Allow**. It asks again after an update.

The version you use is shown at the bottom of **Settings**, **General**. The [changelog](CHANGELOG.md) says what is new. To build the app yourself, see [Development](docs/development.md).

## First run

A guided setup opens the first time. It helps with what macOS has to allow, checks that your microphone hears you, sets up a model or a Codex connection, lets you try your dictation shortcut and offers **Open at login**. Skip any step; **Settings**, **General** opens it again. To set things up by hand:

1. Open **AI Models**.
2. Choose a speech model and download it. The recommended one is marked. Then choose **Use Model**.
3. Download the speaker model too. Without it you still get the full text, but not who said what.
4. For summaries, titles and the Assistant, download a model under **Summaries and Assistant** too. For search by meaning, download the small one under **Search**. The recommended ones are marked. You can do both later.
5. Choose **Start Recording**. It records at once. Allow the microphone when macOS asks. macOS then asks once more, for the sound of your Mac: choose **Allow** there too, or the other people on a call are not recorded. You can change the title, microphone and language while it records.

Do you use Handy, FluidVoice or another AI app? Models they have already downloaded appear under **Already on this Mac**. Choose **Use Model**; nothing is downloaded again. This includes FluidVoice's Cohere, Parakeet and speaker models on macOS 26 or newer.

No internet on this Mac? Download the model files on another computer and use **Import Local Model**.

## Finding things

- **Record** is in the top bar of every page. While something is recorded, the pause, stop, mute, microphone and language controls are there instead. **Mute** records silence in place of your microphone; the other people on a call are still recorded.
- The **calendar** beside your meetings shows the meetings of a chosen day. If you turn on **Show events from your Mac's Calendar** in **Settings**, **General**, it also lists that day's events from the Calendar of your Mac, and a recording can take the name of one. They are only read, and nothing of them is kept or sent. See [The Calendar of this Mac](docs/calendar.md).
- **Search** (⌘K) finds meetings by any word that was said, and folders and actions by name. ⌘[ and ⌘] go back and forward.
- **Ask** (⌘J) opens the Assistant. It answers questions about one meeting or all of them and shows where the answer comes from. Ask it anything else too, such as an explanation, a letter, a translation or some code; it answers from what the chosen model knows, without the internet. It can also rewrite, translate, take notes and sort meetings into folders. You see each change first and can undo it.
- **Similar names:** ask about a name that is spelled differently in the meeting, and the Assistant looks for the closest one and tells you. Say "check similar spellings" to look again.
- **Online models:** use **Codex** with your ChatGPT plan, or **Antigravity** with your Google account, in place of the model on your Mac. Choose **Connect** in **Settings**, **AI apps**, then pick a model below the question field. It answers, makes the changes you ask for, and writes the summaries and titles of new meetings; one switch keeps summaries on your Mac. Off until you connect it. What you ask and the parts of your meetings needed to answer are then sent to that company; sound is not. See [Online models](docs/online-models.md).
- **Voice to text:** your Mac writes down what is said. If you prefer, choose **Codex** (experimental, with your ChatGPT plan), or **Deepgram** or **OpenAI** with your own key, under **Speech** in **AI Models**. The sound of dictations and recordings is then sent to that company; the app asks first. With Codex, the live words become the transcript, also when you mix languages such as Tamil and English. Speakers are always told apart on your Mac.
- **Search by meaning** helps the Assistant find what was said in other words or another language. It needs the small model under **Search** in **AI Models**. The index is made while the Mac has nothing else to do, stays on it and is encrypted.
- **Storage**, in **Settings**, shows what recordings, meetings, the search index, models and the Trash take, and cleans each of them. You are asked first, and recordings without a finished transcript are kept.
- **My notes** in a meeting, also while you record, take text, checklists, links, pictures and files. They save by themselves. You can edit the summary in the same way.
- The **sparkle** below a summary or your notes opens a field at the bottom of the page: choose **Polish**, **More professional** or **More casual**, or say what to change. The **clock** beside it lists earlier versions; read one in full before you bring it back.
- The **floating button** at the edge of the screen types what you say into any app. Press it or tap ⌥, speak, and press again. macOS asks once to allow this under **Accessibility**; without it the text is copied. Music and videos go silent while it listens. Undo is in its right-click menu. Drag the button to the left, bottom or right.
- List what you have to do while you dictate, counted or not, and you get a list. **Tidy up my words** also fixes grammar and spelling, if you have a summary model, and never swaps your words for others. **Writing style** can write your text anew, professional, casual, short or as you describe it, and is off until you choose one. All of this is in **Settings**, **Dictation**.
- **Pressed Esc by mistake?** Nothing is typed, but your words are kept in **Dictations** (if you keep them) and offered on a small card to copy or paste.
- **Say it again to correct it:** "AGUI, I mean AG-UI" writes "AG-UI", and a name followed by its letters is written as spelled. Several long questions in a row become a list.
- **Dictionary**, in **Settings**, teaches the app names and words it gets wrong. Give as many examples of what it heard as you like, separated by commas. **Match similar words** also corrects what only comes close. Correct a name right after dictating it, and the app remembers it, unless you say no. Change any other word, and it asks whether to always write it that way.
- Say **emoji and tags** by name: "heart emoji", "tag Priya", "slash chart". **Voice shortcuts** write a longer text, such as your address, for a few words. With **Send when I say "send it"** the message goes off too, or with **Send automatically** after everything you dictate, if you turn that on. Apps can have a **style of their own**.
- **Change Selected Text**: select text in any app, press the shortcut you chose and say what to do, such as "make this shorter". It needs a summary model. Another shortcut pastes your last dictation again.
- **Improve Selected Text** (⌥R): select text in any app and a small card shows its spelling and grammar mistakes and writes a new version: fix grammar, rephrase, shorter, translate, or what you ask for. Check it, then **Insert** replaces the selection. New versions need a summary model. **Writing memory**, in **Settings**, **Writing**, keeps your own instructions and examples of how you write, encrypted, once you turn it on.
- **Check while I type**, in **Settings**, **Writing**, underlines mistakes in what you type in other apps, with a menu to fix them. It is off until you turn it on, because the app then reads the text field you type in. macOS checks the text on your Mac; nothing is saved or sent. See [writing](docs/writing.md).
- **Dictations** is a page with what you dictated, by day, which you can search. It is encrypted and limited to 500 dictations and 30 days, and **Keep what I dictate** turns it off. If you used an earlier version, it stays off until you turn it on. ⌥V pastes the last dictation again.
- **Quick Notes** (⌥Q) and the small **Notetaker** window (⌥M) open from the same button. Change the shortcuts or hide the button in **Settings**, **Dictation**.
- **Notetaker chat:** ask about the meeting in the field at the bottom of the Notetaker. Drag the chat's upper edge to change its height. Other apps can cover the Notetaker unless you pin it with **Keep on top**.
- **Calls:** when another app, such as Discord, Zoom or a browser, is in a call, a small bar with its icon offers **Start Notetaker**. It goes after a few seconds and waits on the floating button until the call ends. You can turn this off in **Settings**.
- **Corrections while you dictate:** say "Monday, sorry, Tuesday" and "Tuesday" is written. Right-click the floating button and choose **Copy Last Dictation** to get your last text again; it is kept for 10 minutes and never saved.
- **Folders** in the sidebar group meetings. Point at a meeting and choose **Add to Folder**. The folders can be folded away. Right-click a folder to give it an icon and a colour.
- **Trash** keeps deleted meetings for 30 days. Restore one, or delete it for good there.
- **AI apps** on this Mac, such as Claude, can read your meetings if you allow it in **Settings**, **AI apps**. It is off until you turn it on. Such an app may send what it reads to its own online service. See [AI apps](docs/ai-apps.md).
- Turn on the preview at the top right of **Meetings**, then point at a meeting to see how it begins and where its recording is saved. In a small window choose **…**, then **Details**. The recording is encrypted: only Meeting Desk can open it.
- **…** beside a model in **AI Models**, then **Show in Finder**, opens its folder. **Remove**, deletes it and frees its space.
- ⌘B makes the sidebar small. The button at its foot switches between light and dark.

## How a meeting flows

1. **Record** with one or more microphones. On a call, the other people are recorded too, also when you wear headphones. This works with any app: Discord, Zoom, Teams, or Google Meet in a browser. Or drop audio files or a folder on the window, or choose **Import Audio**. WAV, MP3, M4A, MP4, AAC and FLAC work. Your original files are not changed.
2. On a Mac with enough memory, words appear while people speak. This is a draft, and its speakers are guesses. You can ask the Assistant what you missed. On a call, each side is written from its own sound.
3. When you stop, the transcript is made for you. What you saw while recording is saved at once and stays readable until the final transcript replaces it. A small card in the sidebar shows the progress. You can keep working, or quit. Unfinished work continues the next time you open the app.
4. With a summary model, a summary with decisions and to-dos follows, and the meeting gets a title. A title you typed stays. For meetings from before, choose **Summarise all** on the Meetings screen.
5. **Review** the transcript. Play a passage or the whole recording, at 0.5 to 2 times the speed, with the word being heard highlighted (an estimate). Correct the text and name the speakers. Passages the app is unsure about are marked.
6. **Finish the review.** By default this removes the recording for good and keeps the transcript. You can change when recordings are removed in Settings.

To record more of a finished meeting that was recorded in the app, open it and choose **Resume Recording**. To delete the audio of one meeting and keep its transcript, use the menu of the player.

While it records you can look at other meetings, models and settings. The recording stays in the sidebar, one click away. Closing the window does not stop a recording. The app stays in the menu bar.

## Known limits

- Transcripts contain mistakes. Check names, numbers and anything important.
- Speaker labels can be wrong, most often in quick replies, when people speak at once, and with voices that sound alike.
- The app does not know who people are. You name the speakers in each meeting.
- Languages differ in quality, and not every model knows every language.
- Everything your Mac plays while you record is recorded, also music and notification sounds. To record your microphone only, turn off **Record the other people on calls** in **Settings**, **Recording**.
- Meeting Desk does not tell the other people that you are recording. Ask them first; in many places you have to.
- Summaries, translations and what the Assistant says can contain mistakes, above all with a small model. Check names, numbers and decisions in the transcript.
- The calendar reads only the Calendar of your Mac, and only if you turn that on. It signs in to no calendar service, and it shows the name and time of an event, not its people or place.
- If the app's Keychain items are deleted, existing meetings cannot be opened again.
- The app is not notarised by Apple, so macOS warns about it on other Macs.

## Documentation

- [Development, build and installation](docs/development.md)
- [Changelog](CHANGELOG.md)
- [Architecture](docs/architecture.md)
- [AI apps](docs/ai-apps.md)
- [Assistant](docs/assistant.md) and [notes](docs/notes.md)
- [Audio pipeline](docs/audio-pipeline.md)
- [Writing in other apps](docs/writing.md)
- [Models](docs/model-management.md)
- [Security and recovery](docs/security.md)
- [Testing](docs/testing.md) and [benchmarks](docs/benchmark-results.md)
- [Reference analysis](docs/reference-analysis.md)
- [Third-party notices](THIRD_PARTY_NOTICES.md)
- [Engineering rules](AGENTS.md)

## Contributors

Thank you to everyone who has worked on Meeting Desk.

<a href="https://github.com/jacksonkasi1/meeting-desk/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=jacksonkasi1/meeting-desk" alt="The people who contributed to Meeting Desk" />
</a>
