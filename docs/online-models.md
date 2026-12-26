# Online models

The Assistant can use a model of Codex (with a ChatGPT plan) or Antigravity (with a Google account), if the app is on this Mac and the person is signed in to it. Nothing is connected at first, and the model on this Mac stays the default.

Related: [assistant](assistant.md), [security](security.md), [model management](model-management.md).

## What a person decides

| Decision | At first | What it allows |
|---|---|---|
| Connect an app, in Settings › AI apps or AI Models | Off | Its first model answers and writes summaries. A dialog says before what is sent, and to whom |
| The Assistant's model | On this Mac | Questions, and the parts of meetings, notes and names needed to answer |
| Let it see pictures in your notes (Codex) | On after connecting, as the dialog says. Off for those who connected before 0.10.0, whose dialog did not say it | The pictures in the notes of the meetings a question or a summary is about. Ends when a model of another app is chosen |
| Write summaries and titles with it | On after connecting, as the dialog says | The words of every new meeting. Ends when a model of another app is chosen |

- **Dictated and selected text stays on this Mac**, whatever is chosen (`crates/engine/src/writer/chosen.rs`).
- **No model steps in for another.** If an online model fails, the answer says so. A local one is never replaced by an online one, or the other way round.
- **Block internet access** in Settings also stops these models.
- These models never get sound. Who hears it is a separate choice, see [Voice to text](#voice-to-text).

## How it works

`crates/online` starts the maker's own unchanged program and speaks to it in lines of JSON. The program signs in by itself; no password or token passes through Meeting Desk. The engine sees an ordinary `TextProvider`.

- **A private folder.** Each program starts in a new empty folder that only this user can open, with an almost empty environment, so that no API key in it is used. The folder is removed when the program ends, and after a crash at the next start of the app.
- **Codex** runs as `codex app-server`. Each question is a thread that Codex does not save. Its tools, web search and the person's own MCP servers are off, and it has a read-only sandbox. Every wish it sends back is refused. Only a ChatGPT plan is accepted, not an API key, which would cost money for each question.
- **Antigravity** runs as `agy -p`, one program for each question. It cannot be started without tools, so a hook refuses each one and its sandbox is on. Its own files, which hold the conversation, are in the private folder. Its setting for sharing usage data is off there.
- **A tool ends the answer.** If either app begins to use one all the same, it is ended and the person is told.
- **At most 48,000 tokens** go out with one request, by a careful estimate.
- **Pictures** in the notes go to Codex as data in the same line as the question, from memory and never through a file. Only models whose entry in `model/list` takes images get any. Antigravity gets none: its standard input accepts text blocks only, and a file would leave a readable picture on the disk.
- **At most 6 pictures and 8 MB** go with one request, in PNG, JPEG or WebP. Each counts as 3,000 of the 48,000 tokens. What does not fit is left out, and the answer to a question about pictures says so. Pictures are not made smaller, because the app has no decoder for them.
- An online model is told the form of an answer that a program reads. It cannot be held to it as a local one is, so every such answer is checked as always.

## Voice to text

Who turns speech into words is one choice (`OnlineSettings.voice`), at the top of AI Models › Speech and in Settings › AI apps. While nothing is chosen, the speech model on this Mac does it and no sound is sent.

| | Codex | Deepgram | OpenAI |
|---|---|---|---|
| Needs | The connected app | The person's key | The person's key |
| Costs | The ChatGPT plan's allowance | Billed per minute | Billed per minute |
| Dictation and live words | Yes | Yes | Yes |
| Transcript of a recording | Yes, made of its live words | Yes | Yes |
| Transcript of an added file | No, this Mac writes it | Yes | Yes |
| Times of words | No | Yes | No, so each phrase goes to one speaker |
| Model | See `voice/codex` | `nova-3` | `gpt-transcribe` |

- **A dialog first.** It says that the sound of dictations and recordings is sent, to whom, and who pays. Connecting Codex and sending it sound are two questions. Saving a key switches nothing on.
- **What is sent** to a key service: each phrase as a WAV file from memory, the language or the likely ones, and names from the dictionary. Silence is not sent. Not sent: titles, speakers, notes. Speech is found and speakers are told apart on this Mac.
- **One request for each phrase** (`crates/online/src/voice/keyed`), over HTTPS to one fixed address, without redirects. It is sent once more only if the connection failed, never after a refusal or a slow answer, which could be paid twice. A phrase is never given again just to show it sooner.
- **Codex** (`crates/online/src/voice/codex`) arranges a live voice call by itself (`thread/realtime/start`), and the sound goes straight to OpenAI over an encrypted connection (WebRTC). No sign-in passes through Meeting Desk. The interface is marked experimental by its maker.
  - It hears only as fast as people speak, so it is not asked twice: its live words become the transcript, word for word and in the languages they were spoken in (`crates/engine/src/live/kept.rs`). After Stop the app waits up to 30 seconds for the last ones. Speech of 0.8 seconds or more that no line covers is then sent once more. **Transcribe again** sends the whole recording, and takes about as long as it. Without live words, the transcript is made that way too.
  - Sound that had to wait, as while connecting, is caught up with (`pace.rs`): pauses are left out, and speech goes up to about 1.5 times as fast at the same pitch.
  - In the one recording whose times were kept, the last word before each pause arrived 1.1 to 1.25 seconds after the sound of speech had ended. Codex sends a place in the call with each word. Dictation ends when the last word has come by these rules, or after 1.35 seconds without one, and later if words have been arriving late. This was tested with a stand-in for Codex, not measured again with the real one.
  - Words come in pieces. A piece that arrives after its line ended goes back to that line if it does not begin a new word, or if it came sooner than the next line can have been understood. Where Codex says at what place in the call a word was said, that decides instead: a word said before the sound of the next line went out belongs to the line before (`is_of_line_before` in `link.rs`). Lines also end when the other side of a call begins to speak, and a word of one side must not open the line of the other. A piece without a space is taken as the rest of the word before it. Codex also begins a new stretch of speech without one, so a piece in Latin letters that comes 250 ms or more after the last one is a word of its own (`begins_a_word`); the pieces of one such word come within one step of the service. Other scripts come letter by letter and are joined as before. This rests on what was seen of the service and is not measured.
  - **One call, one side at a time.** With a microphone and the computer's sound, the call is given the side that speaks, and the microphone while both do (`crates/engine/src/live/listener.rs`). A second call for the other side would take the allowance twice while both speak and may be refused, so there is none. What the computer played under the person's words is not written live. After Stop, the speech of each track that no line of its own side covers is sent once, as before: this costs about as long as those stretches, and no more than a second call would have.
  - **The last words.** `misses_words` in `link.rs` counts the clear speech sent after the place of the last word. From 200 ms on another word must come, and it is waited for up to 4 s after speech. Only stretches as long as speech count, not clicks. Until a new call has given its first word, it is taken to be 1 s late. Without missing speech the usual 1.35 s and what the call is late are enough. What comes after the last line was taken is added to it.
  - Pauses are not sent as speech; after 5 minutes without sound from us it hangs up (`IDLE`), and so does a dictation's call that nobody used for 5 minutes (`SERVICE_STAYS`). Until then the call is open and carries digital silence, never the microphone, which is closed; this may count towards the ChatGPT allowance. It ends at once when the service is switched off. A sleep of the Mac or another way to the internet makes the next dictation connect anew. While Codex is chosen, its program waits, started, without a call, so that nothing is sent. The next words then start a new call. Measured with three silent calls on 25 December 2026: 2.5 seconds with a program that has to be started, 1.3 and 1.4 seconds with one that waits.
  - It is a conversation, so a model also replies after a pause. Its voice and words are dropped, but may count towards the allowance. No setting was found that turns them off.
  - It gives no word times and no certainty, and names from the dictionary are only advice to it.
- **Deepgram** is asked not to use the sound for training (`mip_opt_out`, which may change the price) and to leave names out of its usage records (`redact_usage`). Languages: a chosen one if it knows it, otherwise it tells some 55 apart by itself, among them English, Hindi and Tamil. Others, such as Malayalam and Punjabi, have to be chosen.
- **OpenAI** says it neither keeps the sound of this request nor trains on it. It names no list of languages. One it refuses as a hint is left out, and it finds out by itself.
- **The key** is checked by asking for the projects (Deepgram) or the model (OpenAI). A key limited to transcription may not be allowed to look those up; it is then accepted, and a problem shows at the first use.
- **Switching off counts at once.** The saved choice and "Block network" are checked before each piece of sound is sent (`crates/engine/src/voice.rs`). Live words then go on with the model on this Mac. A dictation or transcript that was being sent stops and says that the service is no longer chosen. What was sent before cannot be taken back.
- **No other service steps in.** If the chosen one fails, the app says so.
- **Antigravity** offers no voice to other apps.

What the key services do was read in their documentation on 25 December 2026. Nothing of it was tried with a real key.

Codex was tried on 25 December 2026 with three invented recordings in computer voices, 6 to 11 seconds long, on an Apple Silicon Mac with a ChatGPT plan: two in English, one with a pause of two seconds, and one in Tamil. No word was wrong or missing. It connected after 2.8 to 3.8 seconds, and the last words were there 1.0 to 1.4 seconds after the sound. Real rooms, accents, several people and long calls were not measured.

A fifth recording was sent after 5 seconds of waiting, to try the catching up: no word was wrong or missing, and the last words were there 1.6 seconds after the sound. A real recording of a minute, one person who mixes Tamil, English and a little Hindi, was then transcribed again in the app (0.10.2): Tamil came in Tamil letters and English in Latin ones, Hindi in Tamil letters, and one late word stood on the wrong line. Mistakes were not counted.

## Limits

- What OpenAI and Google do with the text follows from the person's agreement with them. Google may use it to improve its products, and people there may read it.
- The apps are found in their usual places. That a program there is the maker's is not checked.
- A question may take several requests, which count towards the person's allowance.
- Claude Code is not offered. Anthropic does not let other products use the sign-in of a Claude plan. Claude can read the meetings the other way round, see [AI apps](ai-apps.md).

## Tests

`crates/online/src/voice/keyed/tests.rs` uses a small server on this Mac in place of the services, and `voice/codex/tests.rs` a second connection on this Mac in place of OpenAI. `cargo run -p md-online --example voice -- talk.wav` sends one recording through the real Codex, which counts towards the allowance. `crates/online/src/tests.rs` uses small scripts in place of the programs, so nothing is sent. `cargo run -p md-online --example apps` lists the real apps and their models, without asking a model anything. `cargo run -p md-online --example ask` sends one made-up question to each of them, which counts towards the allowance.
