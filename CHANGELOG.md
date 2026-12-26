# Changelog

What changed for people who use Meeting Desk. Newest first. Each version has a download on the [Releases page](https://github.com/jacksonkasi1/meeting-desk/releases).

## 0.12.0 (26 December 2026)

### Added

- **Say a word again and only the right one is written.** "AGUI, I mean AG-UI" becomes "AG-UI", and so does "not AGUI, I mean AG-UI". A name followed by its letters, "Meier, M E Y E R", is written as the letters spell it; say "hyphen" for a hyphen. This happens only where the second word is the first one in another spelling. An ordinary "no" or "I mean" takes nothing away. It is done when the dictation ends; the words shown while you speak stay as they were heard.
- **Several long questions become a list.** Three or more questions in a row, of about 25 words or more, are written as points under what you said before them. A question that only goes on with the one before stays with it. If you begin one with "About the dashboard," or "Regarding the login," that name stands before the question. In Discord, Telegram, Obsidian, Notion and Linear the name is bold; everywhere else the text has no signs for it. It belongs to **Tidy up my words**.

### Changed

- **Esc no longer loses what you said.** It still types nothing. What you said is written down, kept in **Dictations** if you keep them, and shown on a small card with **Copy** and **Paste** for a few seconds. Esc again, or ×, closes it. Nothing is copied or sent by itself. If you said nothing, nothing is shown. The × button on the bar still throws a dictation away.
- **Corrected words are noticed more often.** After a dictation the app notices a correction a second and a half after you stop typing, without Return and also in slow apps. Several words corrected in one go are each offered, one after another; the bar says how many follow. Apps built from web pages, which did not show their text before, are now asked for it the way a screen reader asks.
- **Dictating no longer holds meetings back when it needs nothing of this Mac.** If a service hears your dictation and it is typed as you said it, a meeting goes on being transcribed beside it. Otherwise a meeting still gives way, and now says so: **Waiting while you dictate**, or **Waiting for the recording to end**.
- A meeting that gave way loses less work: where speech is, the languages found so far, and who spoke in a stretch are saved every few seconds, not only when a long stretch is complete.
- **The top bar starts in one row.** The buttons of the window, the sidebar button, Back and Forward stand close together on one line, with the same room between them, also when the sidebar shows only its icons. In full screen they move to the edge.
- In the recording control of the top bar, the microphone button now mutes. What is recorded and in which language is behind the button with the sliders.

### Fixed

- **Two dictated words are no longer written as one,** such as "exactlyat" for "exactly at". This happened with Codex's live voice after a short pause.
- **A question at the end of a dictation gets its question mark** where the last words can only be a question, such as "can we connect". Codex's live voice sends the sign of a sentence with the next word, and after the last one there is none.

### Good to know

- Without a summary model, taking a word back works for days, months, times, numbers and another spelling of the same word. For anything else, such as one name for another, the model is asked as before.
- The dictation history keeps a text as it was typed, so a question list typed into one of the five apps shows its signs for bold there. **Paste Last Dictation** leaves them out in any other app.
- A dictation that is tidied, or that changes selected text, uses a model on this Mac, so a meeting still waits for it and for ten seconds after it.
- An imported file that is interrupted while it is being read in still starts that step again.
- **Mute your microphone while recording.** The button is in the recording control of the top bar and in the Notetaker. While it is on, nothing you say is recorded or written down, the other people on the call are still recorded, and the time of the meeting goes on. A line on the recording says so, with **Unmute**.
- **Events from your Mac's Calendar.** Turn on **Show events from your Mac's Calendar** in **Settings**, **General**, or choose **Show Calendar Events** in the calendar beside your meetings. The events of the chosen day are listed under your meetings, and one button starts a recording with the name of an event. It is off until you turn it on, works without the internet, needs no sign-in, and only reads: nothing of your Calendar is kept or sent.
- macOS asks once whether Meeting Desk may read your Calendar. It asks for full access because macOS offers no access that only reads events; Meeting Desk never changes one.
- A muted stretch is silence in the recording of your microphone. It cannot be brought back afterwards.
- **Improve Selected Text.** Select text in any app and press ⌥R, or choose it in the menu of the floating button. A small card shows the spelling and grammar mistakes macOS finds, each with a menu to fix it, add the word to your words or dismiss it. **Fix Grammar**, **Rephrase**, **Shorter**, **Translate** and your own instruction write a new version with the summary model on your Mac. **Insert** puts it in place of the selection, **Copy** copies it, **Regenerate** asks again. You can drag the card, and Esc closes it.
- **Writing memory**, in **Settings**, **Writing**. Turn on **Follow my writing style**, write your own instructions once, and add rules or texts that sound like you. A new version you insert from the card is remembered as an example, up to twelve. Everything remembered is listed there, and you can edit or delete each one. It is kept encrypted with your settings and is off until you turn it on. **Also when I dictate** tidies dictated words the same way where you chose no other style.
- **Check while I type**, in **Settings**, **Writing**, off until you turn it on. Meeting Desk then reads the text field you type in, in any app, each time you pause, and macOS checks it on your Mac. A line appears under each mistake, red for spelling and blue for grammar; click it to fix the word, add it to your words or dismiss it. Where an app does not say where its text stands, a small dot at the corner of the field has the same menu. Nothing that is read is saved, logged or sent. Password fields, terminals, code editors and password managers are never read.
- With an online model connected, **Write new versions online** in **Settings**, **Writing** lets it write the new versions of a selected text. It is off until you turn it on, the card then says **Online** with the name of the model, and the selected text and your writing memory are sent each time you ask. Spelling and grammar are always checked on your Mac.
- The card and the check need macOS's permission under **Accessibility**, the same one as typing what you dictate.
- The lines under mistakes go as soon as you type, scroll or click, and come back when you pause. They were tried in a plain macOS text field; how well an app says where its text stands differs, and the dot is shown where it does not.
- Grammar found by macOS is little: doubled words, capitals, some agreement. Ask for **Fix Grammar** on the card for more.

## 0.11.1 (26 December 2026)

### Changed

- **The words you saw while recording are kept.** They are saved, encrypted, every few seconds and when you stop. The meeting shows them on its Transcript tab until the final transcript replaces them: while it waits behind another meeting, while it is transcribed, after you start another recording, and after the app was closed or crashed. Searching meetings finds them. They cannot be edited; editing starts with the final transcript.
- If the final transcript fails or is cancelled, these words stay, with the reason and **Try again**.
- A meeting that waits no longer shows a full page saying so when it has such words: one quiet line above them says whether it waits or is being transcribed. The small wheel on the Transcript tab turns only while it is being transcribed.

### Fixed

- A speaker model that goes missing while a meeting is transcribed no longer fails the meeting: the transcript is written without speakers.
- The message about a model that is not installed names the page as the app does: **AI Models**.

### Good to know

- Meetings recorded with 0.11.0 or earlier have no saved words from the recording, so they still show the notice until they are transcribed.
- While you record with live words, or dictate, and for ten seconds after a dictation, no meeting is transcribed. A meeting being transcribed then goes back to **Waiting to start** and carries on afterwards from where it was.

## 0.11.0 (26 December 2026)

### Added

- **A guided setup on first run:** what macOS has to allow, a check that the microphone hears you, the models or a Codex connection, a first dictation with your shortcut, and Open at login. Every step can be skipped. **Settings, General** opens it again.
- **A calendar beside your meetings** shows the meetings of a chosen day. It shows only what is in the app and connects to no calendar.
- **Dictations** is a page with what you dictated, by day, with search, Copy and Delete. **⌥V** pastes the last one again. If you used an earlier version, keeping dictations stays as you had it.
- **A quick chat in the Notetaker,** above the question field. Drag its upper edge to change its height.
- **Keep on top,** a pin in the Notetaker.
- **Listen to a recording again** on the Transcript tab, at 0.5 to 2 times the speed. The word being heard is highlighted; this is an estimate and can run early or late.
- **Delete the audio of one meeting** from the player. The transcript stays.
- **Resume Recording** on a finished meeting that was recorded in the app. The new words are added below the old ones.

### Changed

- **A new look,** with a top bar. One Record button, and the controls of a running recording, are on every page.
- Folders fold away, and a new folder is made in one dialog. The three texts of a meeting are copied from one menu.
- **The Notetaker no longer stays above other apps** unless you pin it.
- **Live words with computer sound:** each side is written from its own sound, so a video or music no longer covers what you say.
- A long list of meetings opens much faster, and long recordings are lighter on the Mac.
- AI Models is tidier.

### Fixed

- Adding the other people of a call from the Notetaker no longer ends in an error.
- A correction in the transcript is saved when a shortcut leaves the meeting.
- After you resume work, the rest of a cut word is kept.
- Stopping a recording still keeps its audio when its length cannot be saved.
- A file that could not be imported no longer leaves an empty meeting.
- A downloaded model is no longer overwritten by a web page sent in its place.
- A model made of several files can be imported without internet.
- Saving a setting no longer undoes one saved elsewhere, such as your microphones.
- Allowing the internet again wakes the online model at once.
- Quitting asks only once.
- A search that fails now says so, instead of "Nothing found".
- **Today** and **Yesterday** change after midnight.
- A passage keeps its playing mark when an earlier one failed.
- One recording that cannot be erased no longer keeps the others from being removed.
- The Assistant finds meetings of "this month".
- The Assistant gets the days right when the clocks change, and the start of the week far ahead of UTC.
- "Add to my notes" stays with the open meeting.
- Sorting the meetings of the last months by customer no longer makes folders by month.
- Mentioning a title, folder or fix, or asking about deleting, no longer proposes that change.
- Clicking a change during **Apply all** applies it only once.
- The Assistant says when the meetings of an undone folder are in the Trash.

### Not yet checked on real hardware

- The sound of playback, at any speed, and live words with loudspeakers in a real room.
- How the Notetaker sits among other apps' windows.

## 0.10.7 (25 December 2026)

### Changed

- **Any word you change after dictating is offered,** not only a name that sounds alike. The bar shows both words: Save “Monday” → “Tuesday”? A misheard name still saves itself after three seconds. Any other word is saved only if you choose Save, because it is then always replaced.
- Meeting Desk looks for changes for two minutes, not 30 seconds, also in code editors, and notices several of them, one after the other.
- **Settings, Dictation, Speed** also says whether a changed word was noticed, and if not, why: some apps do not show their text to others.

### Fixed

- **The last words of a dictation are no longer lost** when Codex answers slowly, as it does on a new connection. The app knows how much was said since the last word, and waits up to 4 seconds for it. When every word has come, it ends as quickly as before.
- Four more ways in which Codex could lose words are closed: the last sound of a line that was not sent, words that came just after the last line was taken, a short last word on a new connection, and noise or a key click that hid the end of speech.
- A dictation that you cancel sends nothing more, and nothing of it reaches the next one.
- The first dictation starts a little sooner: Codex connects while speech detection is still loading, and what you said meanwhile is passed on at once.
- What is said while Codex connects is no longer shortened as hard as in 0.10.5, so that words are not lost.
- One slow answer from the other app ended the look for changes at once.
- Changes were missed in text fields that end with a line of their own or drop the first space.
- Two changed words in one text were taken for one long change, and nothing was offered.

## 0.10.6 (25 December 2026)

### Changed

- **Dictation with Codex stays fast.** The connection now stays open for 5 minutes after you dictate, not 30 seconds, so the next dictation does not have to connect again. Your microphone is closed meanwhile and only digital silence is sent. The connection may count towards your ChatGPT allowance. It ends at once when you switch Codex off for voice to text, and when you quit.
- **During a recording,** the connection also stays open through pauses of up to 5 minutes.

### Fixed

- After sleep or a change of Wi-Fi, the next dictation connects anew at once and does not speak into a dead connection.
- A word that arrives after a dictation has ended no longer opens the next one.
- A waiting Codex connection no longer holds up summaries and the search index.

## 0.10.5 (25 December 2026)

### Fixed

- **Less waiting after you stop.** The click of the key that ends a dictation could be taken for speech, and then the app waited for a word that never came. So short a sound no longer counts.
- **Tidying is asked once.** When a correction was refused, the model was asked a second time while you waited. Now your words are written as you said them. Tidying also gives up sooner if the model is slow, and reads shorter instructions when your text cannot be a list.
- **Codex connects while the microphone opens,** not after it, and what you said meanwhile catches up sooner because longer pauses are shortened more.

## 0.10.4 (25 December 2026)

### Added

- **See where the time goes.** Settings, Dictation, Speed shows how long each step of your last 10 dictations took: until it was ready, first words, last words, tidying and paste. You can copy the list. It holds times only, never your words, and is gone when you quit.

### Changed

- **Your words stay your words.** The app used to write dictated text anew by default, and that could change what you meant. Now it only fixes grammar and spelling, leaves out "uh" and repeated words, and makes lists of points you count. If a correction would use another word, change who does what, or add or lose a "not", your words are written as you said them.
- **One switch for it.** "Format automatically" and "Fix grammar" are now "Tidy up my words", on by default. "Writing style" starts with "My own words", also if another style was on before. You can still choose professional, casual, short or your own description. Styles you set for single apps stay.
- **Corrected words save themselves.** When you correct a name right after dictating, a small bar says "Save", and after three seconds the word is saved to your dictionary without a click. Choose Don't save to refuse, or Undo to take it back.

### Fixed

- **No missing space before a late word.** With Codex, "like that" could become "likethat".
- **Corrections in Meeting Desk's own texts are noticed.** Until now a corrected word was only noticed in other apps. Now it works in My notes, summaries, Quick Notes and the Assistant's question too, for two minutes after dictating.
- **Codex is ready sooner when you dictate.** The app used to start Codex anew after a while, which took 2.5 seconds before it could listen. Now Codex waits in the background while it is chosen for voice to text, and is ready in about 1.4 seconds. While it waits, it has no call and no sound is sent. It takes about 80 MB of memory.
- **The next dictation starts at once for longer.** The call stays open for 30 seconds after you stop, instead of 15. Only silence is sent in that time.

## 0.10.3 (25 December 2026)

### Fixed

- **Codex starts to listen sooner.** Its call now connects while your plan is still being checked, which saves about a second each time it starts. No sound is sent before the plan is confirmed.
- **Dictation with Codex pastes sooner.** It used to wait a fixed time after the last sound. Now it finishes once your last word has arrived, and at once if you paused before you stopped.
- **Words show sooner.** With Codex, sound goes out and words appear about every 0.05 seconds, and the end of a sentence no longer holds up the next one.
- **Dictation with Codex no longer starts late when live words are off.** Codex now hears you while you speak, not only after you stop.
- **A late last word stays on its line.** With Codex, the last word of a sentence could open the next line, such as "also" after "I can talk in Tamil".

## 0.10.2 (25 December 2026)

### Fixed

- **Your words stay in the language you spoke.** With Codex, the live words now become the finished transcript. Before, the speech model on your Mac wrote everything again after you stopped, and could turn Tamil mixed with English into English-sounding nonsense. Speakers are still told apart on your Mac.
- **Live words with Codex catch up.** Sound that waited, as while Codex connects, is caught up with instead of staying behind for the rest of the talk.
- **The end is no longer cut off.** When you stop, the app waits for the last words before it finishes the transcript.
- **Words are no longer broken over two lines**, such as the last letter of a Tamil word, and the start of a line is no longer heard twice.

### Changed

- With Codex, **Transcribe again** sends the recording to Codex, and takes about as long as the recording. Files you add are written on your Mac, as before.

## 0.10.1 (25 December 2026)

### Changed

- **A thinner sidebar.** With its names hidden (⌘B), it takes about a third less width, without the empty space beside the icons. During a long recording it shows the time as 1h12.

## 0.10.0 (25 December 2026)

### Added

- **Choose who turns speech into words.** **Voice to text** is now the first thing under **AI Models**, **Speech**: this Mac as before, Codex with your ChatGPT plan, or Deepgram or OpenAI with your own key. It is in **Settings**, **AI apps** and in the search (⌘K) too.
- Nothing changes until you choose. Before a service is used, the app says that the sound of your dictations and recordings is sent there, and what it costs. On this Mac, no sound is sent.
- A key is checked without sending sound, kept encrypted on your Mac and never shown again. **Remove Key** deletes it.
- Choose **On this Mac** at any time, even while you record: no more sound is sent from then on.
- While a service is chosen, a small cloud shows it as you dictate, and a line says so while you record. Speakers are always told apart on your Mac.
- **Codex can see the pictures in your notes.** Ask what a slide or a whiteboard in **My notes** shows, and the answer names the picture it comes from. New summaries use them too. If you connected Codex before, switch on **Let it see pictures in your notes** in **AI Models** first; until then none is sent. Models on your Mac and Antigravity cannot see pictures, and say so when you ask about one.

## 0.9.1 (25 December 2026)

### Changed

- **Connect Codex and Antigravity in Settings.** They are now the first thing under **Settings**, **AI apps**. Disconnect and connect again there whenever you like. The same section stays in **AI Models**.
- **Quicker ways there.** The model menu below the question field has **Connect Codex or Antigravity**, and so does the search (⌘K).
- **AI apps** now says clearly which part is which: using their models in Meeting Desk, or using your meetings in other apps.
- **Codex and Antigravity have their own icons**, below the question field, in the model menu and in Settings.
- **A newly connected app does more by itself.** It answers, makes changes, and writes the summaries and titles of new meetings. The dialog says so before you connect, and one switch keeps summaries on your Mac.

### Fixed

- **"Give every meeting a clear title" works again.** It could end with "I could not work out what to change", because one odd word in a model's reply spoiled the whole request, or because a meeting's title shared a word with it. Requests for all meetings no longer depend on that reply.
- When all titles are good already, the Assistant says so.

The README now shows everyone who contributed.

## 0.9.0 (25 December 2026)

### Added

- **Use Codex or Antigravity in the Assistant.** If you have the ChatGPT app or Antigravity on this Mac and are signed in, choose **Connect** in **AI Models**, **Summaries and Assistant**. Codex uses your ChatGPT plan, Antigravity your Google account.
- **Choose the model where you ask.** A menu beside the question field switches between the models on your Mac and the ones you connected.
- **Online summaries, if you want them.** A separate switch lets the connected model write summaries and titles too.
- Online models are off until you connect one. Before that, the app says what is sent and to whom. Recordings and dictated text are never sent, and **Block internet access** stops online models too.

### Fixed

- **Names spelled differently are found.** Ask about a name that the transcript spells another way, and the Assistant uses the closest one and says so.
- **"Check for similar names" works.** Asking again with words such as "check similar names" or "it may be a spelling mistake" looks through your meetings again, instead of answering that there is nothing to change.

## 0.8.0 (25 December 2026)

### Added

- **Ask the Assistant anything.** It now talks like any other AI chat: explanations, letters, translations, sums, ideas and code, from what your chosen model knows. Questions about your meetings still show where the answer comes from. It works without the internet, so it can't look up news or prices.
- **Search by meaning.** With the small EmbeddingGemma model, the Assistant also finds what was said in other words, or in another language than your question. The index is made on this Mac when nothing else is running, is encrypted, and goes with the meeting.
- **Storage** in Settings shows in one coloured bar what takes space: recordings, meetings and notes, the search index, AI models and the Trash. Clean each of them there. You are always asked first, and recordings without a finished transcript are kept.
- **A second speaker model, TitaNet Large.** Download it here, or use the copy another app already has. It hasn't been compared on real meetings yet, so the usual model stays recommended.
- **Parakeet v3 from more apps.** A copy in another file format is converted on this Mac instead of saying "Not used here". The original isn't changed. If its text looks wrong, download our own Parakeet v3 instead.
- Answers show code in a box of its own, with a copy button.

### Changed

- **AI Models** has a tab for each kind: **Speech**, **Speakers**, **Summaries and Assistant**, and **Search**. Each shows its recommended model and what is already on this Mac.
- **Privacy & storage** in Settings is now two sections, **Privacy** and **Storage**.

## 0.7.4 (25 December 2026)

### Added

- **Dictionary has its own place in Settings.**
- **Match similar words.** Turn it on to also correct what only sounds close to a word in your dictionary or to one of its examples. Ordinary words stay as they are. It works while you dictate and is off until you turn it on.

### Fixed

- **Several examples for one word.** Separate them with commas under **Heard as**, and each one is corrected on its own. Before, all of them counted as one long phrase, so none was ever found. Words you saved like that work now, without entering them again.
- An example that ends with a full stop is now also found in the middle of a sentence.

## 0.7.3 (25 December 2026)

### Added

- **More models already on your Mac.** AI Models now also finds models in the folders of other AI apps, for example Gemma 4 E4B for summaries and Whisper Base. Choose **Use Model**; nothing is downloaded again.
- Models that can't be used here are listed too, with the reason.

### Changed

- Whisper files of other apps have readable names, such as "Whisper Base (compact)".

## 0.7.2 (24 December 2026)

### Fixed

- **Send automatically and "send it" now press Return.** Meeting Desk took its own typing for somebody pressing a key, and then sent nothing.
- For the same reason **Undo Dictation** could be missing from the menu, and the space between two texts could be left out in apps that don't tell what is in their fields.

## 0.7.1 (24 December 2026)

### Added

- **Send automatically.** Return is pressed after everything you dictate, so messages go off at once. Turn it on by right-clicking the floating button, or in **Settings › Dictation**. Off until you do, and never in terminals, code editors or password fields.

### Fixed

- **A corrected name is noticed more often:** also when it was heard quite differently ("Cassie" for "Kasi") or as two words, when only its capital was wrong, and when you send the message right after correcting it.
- **"Send it" also works in apps that don't tell what kind of field they have,** such as WhatsApp. Before, nothing happened there.
- **The space between two texts** no longer goes missing after you click or type in between. Meeting Desk now looks at the one letter before the cursor.

## 0.7.0 (24 December 2026)

### Added

- **Emoji and tags.** Say "heart emoji", "tag Priya" or "slash chart" and the sign is written, also in lists. You can turn it off.
- **Voice shortcuts.** Save a longer text, such as your address or signature, and say a few words to write it. Several work in one dictation, while you keep talking. For a shortcut of one word, say "insert" before it.
- **Learn words I correct.** Correct a name right after dictating it, or in a transcript, and Meeting Desk offers to always write it that way. The offer goes after three seconds, and nothing is saved unless you choose **Add**. Next time a name that sounds the same is corrected too. For this, Meeting Desk looks for up to 30 seconds at the text field it typed into, never at password fields, terminals, code editors or password managers. You can turn it off in **Settings › Dictation**.
- **Send by voice.** End with "send it" and Return is pressed for you, never in terminals or code editors. Off until you turn it on.
- **A style for each app.** With **Writing style** on, give Mail another style than your chat app.
- **Change Selected Text.** Select text in any app, press your shortcut and say what to do, such as "make this shorter". Needs a model for summaries. Choose the shortcut in **Settings › Dictation**.
- **Paste Last Dictation**, in the menu of the floating button and as a shortcut.
- **History.** Keep what you dictate, search it, copy it or delete it. Off until you turn it on, encrypted, at most 500 dictations and 30 days.

- **Read an earlier version first.** Choose one in the history of a summary or a Quick Note and it opens in full, with the changes marked. Nothing changes until you choose **Bring back**.

### Changed

- **The AI field** of a meeting now slides up at the bottom of the page, above the line, with its suggestions on top. Suggested changes are accepted or rejected in the same place. Close it or press Esc and the small buttons come back.
- **History** opens as a sidebar on the right instead of a small pop-up, and the page makes room for it.
- **A small circle** shows that your words are on their way, in place of the wide bar. If they are ready at once, you won't see it.
- If the microphone you chose can't be opened, dictation uses another one.

### Fixed

- **Ordinary talk is no longer made into a list** only because it has words such as "first" and "second". A list needs things to do or names of things, or that you say "point one, point two". What you say after the last point becomes a paragraph of its own.
- A last point with "then" but without a number, such as "Then dinner", is now part of the list.
- Two dictations one after the other no longer stick together. After a list, the next one begins on a new line.
- "First call the bank, second send the report" is a list without a pause after "first", and "Monday, sorry, Tuesday at five" is corrected also in the middle of a sentence.
- "Emoji" is understood when it is misheard, such as "Moj".

## 0.6.0 (24 December 2026)

### Added

- **Spoken corrections.** "Monday, sorry, Tuesday" is written as "Tuesday". Days, months, times and numbers need no model; names need a model for summaries.
- **Copy Last Dictation** in the menu of the floating button (right-click). The text stays in memory for 10 minutes, or until the screen is locked, and is never saved.

### Changed

- **Calls in other apps.** The offer to record is now a slim bar with the app's own icon and **Start Notetaker**. It comes sooner, goes after 7 seconds, and waits on the floating Notetaker button until the call ends.

### Fixed

- **Lists in dictated text.** "Point number one" makes a list also when it is heard as "pile number one", and without a comma or full stop before "point number two".
- With a model for summaries, the writing style can now turn things you name one after another into a list by itself. Before, such a list was thrown away.

## 0.5.0 (24 December 2026)

### New

- **A new look.** Flat, neutral and compact, with purple for the one main button and the open tab, in light and dark. The app icon matches.
- **Search everything** with ⌘K: meetings by any word that was said, folders, and actions such as Start Recording.
- **Back and Forward** at the top, also with ⌘[ and ⌘]. The actions of a page are always at the top right.
- **Folders in the sidebar**, with a count, and an icon and a colour that you choose.
- **Trash.** A deleted meeting can be restored for 30 days. After that, or when you choose **Delete Forever**, it is gone.
- **AI apps.** Claude and other apps on this Mac can read your meetings through MCP, if you allow it in **Settings › AI apps**. It is off until you turn it on, and making changes needs a second switch. They never get the sound.
- **Dictionary.** Teach Meeting Desk names and words that it writes wrong, in **Settings › Dictation**.
- **Call reminders.** When an app starts to use the microphone, Meeting Desk offers to record, and asks whether to stop when the call is over.

### Changed

- **Lists without counting.** Say what you have to do, one sentence after another, and it is written as a list, also when you don't say "first" or "second". A word said twice by accident is written once.
- Deleting a meeting moves it to the Trash and offers **Undo**. Until it is deleted for good, its encrypted audio and text stay on this Mac.
- A meeting shows Transcript, My notes and Summary in this order, with its date, people and folder under the title.
- Settings have their sections at the side. Everything about speaking instead of typing is under **Dictation**.
- The preview beside the list of meetings is hidden until you turn it on.
- Meeting Desk has moved to a public repository.

### Fixed

- A file whose import was stopped partway can be transcribed again.
- Two settings saved at the same moment can no longer undo each other.
- Settings stay readable beside the Assistant in a small window.

## 0.4.7 (24 December 2026)

### New

- **Lists by themselves.** Count your points while you dictate ("point number one", "first", "second", "then", "third", "finally") and they are written as a numbered list. "Bullet point" makes a list with dashes, and "new line" and "new paragraph" do what they say. It needs no AI model and takes no time.
- **Numbers in digits.** "Twenty five percent" becomes "25 percent". "Uh", "um" and small words said twice are left out. In English.

### Changed

- **Format automatically**, **Fix grammar** and **Writing style** (Clear) are now on from the start, also if you had 0.4.6. Turn off what you don't want in **Settings › General › Dictated text**.

### Fixed

- Two dictations in a row in another app were written without a space between them.

## 0.4.6 (24 December 2026)

### New

- **Fix grammar.** What you dictate can be corrected before it is written: grammar, spelling, "um" and repeated words. Turn it on in **Settings › General › Dictated text**.
- **Writing style.** Your words can be written clearer, more professional, more casual or shorter. With **My own** you describe how the text should look, such as "a short, polite email with the main points as a list".
- Both work in every app and in your notes, and only on this Mac. They use the model you chose for summaries, and are off until you turn them on.
- Names and numbers are checked. If a correction changes one, or takes too long, your words are written as you said them.

## 0.4.5 (24 December 2026)

### Fixed

- **The floating buttons stayed open.** They now open only while you point at them, and shrink back to the small pill right after. The app checks this itself, because macOS does not always say that the pointer has left. The empty space above the buttons no longer keeps them open.

## 0.4.4 (24 December 2026)

### Fixed

- **The app ended by itself** five minutes after Quick Notes or the Notetaker was closed. That could also stop a model download. A download that was stopped goes on where it was when you press **Download** again.
- **"Once again", "do it again", "try again"** do your last request again. Before, the Assistant took them for a question about your meetings.
- **Answer again** works on every answer. Before, it said that the question had been answered already. Undo the changes of an answer first if you applied them.
- **"Give every meeting a clear title"** proposes a name for every meeting that has words in it. When the model finds none, the first words of the meeting are used. You still see each name before anything changes.
- "Yes" or "do it" after proposed changes tells you where to agree.

## 0.4.3 (24 December 2026)

### New

- **Ask about a time.** "Last 3 days, what did we say about the rent?", "2 weeks ago" or "since Monday" search exactly the meetings of that time.
- **Get your notes.** "Get my notes about the rent" or "Fetch all my notes" shows them word for word, with Quick Notes. No AI is needed for it.

### Better

- Meetings without a name are looked at one by one when a small model finds no name in the list. The answer says how many had too little in them.
- With a larger summary model the Assistant reads up to twice as much for one answer. During a recording the limits stay, so that the live words come first.

### Fixed

- **"null" as a new name.** Such answers of a model are no longer used, for names, folders, summaries, speakers or anything else.
- When there were no meetings from the time you named, the Assistant took all of them. Now it says that there are none.

## 0.4.2 (24 December 2026)

### New

- **Other sounds go silent while you dictate**, so the microphone hears you and not the music or video. The sound comes back when you finish. Videos keep playing meanwhile. It is on by default, you can turn it off in **Settings → General**, and it never happens while you record a meeting.

### Fixed

- **Typing into other apps after an update.** macOS showed Meeting Desk as switched on, but the entry belonged to the version before, so nothing was typed. Press **Type It for Me** or **Allow…**: the old entry goes and macOS asks again. Then switch Meeting Desk on. You no longer need to remove it from the list yourself.

## 0.4.1 (24 December 2026)

### New

- **A side or middle mouse button** can start dictating. Choose it in **Settings → General**. The app under the pointer gets the click too.
- **A short sound** when dictation starts and stops listening. It is silent while you record a meeting, and you can turn it off.

### Better

- The floating button is simpler: three black buttons with clear icons, and a label with the name and its keys. The small arrow is gone; right-click the button for more.
- When your words were typed, nothing pops up any more. The message comes only when they could not be typed, closes by itself and has a close button.
- Settings show a shortcut as keys, and each key as you hold it.
- **⌘⇧** with a key, **F1** to **F12** alone, and ⌃ or ⌘ alone can be shortcuts too. One that is already in use is named.

### Fixed

- **Changing a shortcut** did nothing when you pressed the keys.
- **Undo** did nothing in many apps. It is now in the right-click menu of the floating button and no longer relies on ⌘Z alone. Use it before you type or click anything else.

## 0.4.0 (24 December 2026)

### New

- **Talk instead of typing, in any app.** A small floating button stays at the edge of your screen. Press it, or tap **⌥**, and speak. Press again and the text is typed where your cursor is. Hold ⌥ to speak only while you hold it. Esc cancels. It uses the speech model you already have, and nothing leaves your Mac.
- **Nothing gets lost.** If the text can't be typed, because you clicked somewhere else for example, it is copied and a small card shows it with **Copy** and **Paste**. **Undo** takes back what was just typed.
- **Put it where you like.** Drag the button. The screen dims and shows three places: left, bottom and right.
- **A microphone in My thoughts**, in the summary and in the Assistant's question field. It writes for you there and has nothing to do with the meeting's microphone.
- **Quick Notes.** A small window for a thought in between, with tabs, search, formatting, pictures and earlier versions. Open it from the floating button or with **⌥Q**.
- **A small Notetaker window.** **⌥M** starts a recording without opening the whole app.
- Shortcuts can be changed, and the button hidden, in **Settings → General**.
- While you record: a source in the Assistant's answer goes to that moment, dropped files stay on the recording page, and live words can be copied or asked about.
- **⌘1**, **⌘2** and **⌘3** switch between My thoughts, Transcript and Summary.

### Better

- **A calmer look.** A meeting has a large title with its date and folder below it. What people said starts at the edge of the page, with the time beside the name. Pause, Stop and the question field stand below the words and no longer cover them.
- **Ask from the list.** Meetings and every meeting have a question field at the bottom.
- The preview beside the meetings shows how the summary begins.
- In a small window the page no longer slides out of place.
- Scroll bars are thin and appear only when you point at something that scrolls.
- One icon for AI Models in the sidebar instead of two.
- The Assistant stops when it starts to repeat itself, and answers a greeting like a greeting.

### Known

- To type into other apps, macOS has to allow Meeting Desk under **Accessibility**. Because the app is not signed with an Apple Developer ID yet, macOS forgets this after every update. Remove Meeting Desk from that list, then add it again.
- Until you allow it, use **⌥D** instead of ⌥ alone. The text is copied for you to paste.
- Transforms and the Assistant are not in Quick Notes yet. They work in My thoughts and the summary.

## 0.3.0 (24 December 2026)

### New

- **The Assistant.** Ask about one meeting or all of them, in your own words. Open it with the sparkle button beside a meeting, or from the sidebar as a full page. Answers show their sources: click one to go to that passage. It runs on your Mac with the summary model you chose.
- **It can do things too.** "Translate the summary into Tamil", "Add this to my thoughts", "Make a folder for each project". You see every change first. **Apply**, **Reject** and **Undo** are always there. It never changes a transcript or your notes by itself. It replaces the Organise button.
- **Ask while you record.** "What did I miss?" or "What are the pending action items?"
- **A new recording page.** My thoughts, Transcript and Summary are tabs, the same during and after a meeting. One slim bar holds the time, Pause, Stop and the question field. The microphone is a small button that shows its sound.
- **Speakers while you record.** On a call, the words are marked You or the others as they appear. With a speaker model, different voices get a number shortly after. These are guesses; speakers are worked out again when you stop.
- **My thoughts** is now a real editor: headings, lists, checklists, links, pictures and attached files. Drop any of them on the page. Typing `# ` or `- ` works too.
- **You can edit the summary.** Earlier versions are kept, and you can bring one back.
- **Transforms.** Polish, shorten, make more professional or more casual, fix or translate your notes or summary, or only the words you selected.
- **Smaller buttons.** Search, filters and other small actions are icons with a name and shortcut when you point at them.

### Better

- Every copy shows a small "Copied". Every delete asks in the same way and says what is deleted.
- Going back to the list returns to where you were. Stopping a recording keeps your place in the text.
- If one page fails, the rest of the app keeps working.
- Notes you emptied stay empty, and words typed while a file is added are kept.
- Deleting a meeting also removes what the Assistant answered from it.

### Known

- Answers, translations and rewritten text can be wrong, above all with a small model. Tamil and Hindi from Qwen 3.5 2B are weak: in tests it changed an amount and turned a rejection into an agreement. Check names, numbers and decisions.
- Live words slow down while the Assistant answers during a recording. A small summary model disturbs them less.
- When several people share one microphone, a live line can hold more than one of them.
- Live speakers were tested with computer voices, not yet with real meetings.

## 0.2.1 (24 December 2026)

### New

- **Summarise all.** Meetings from before you had summaries get one with a single button on the Meetings screen. It shows how many are left, and **Stop** ends it. The ones already written stay.
- They wait behind everything else, so a new recording or a summary you ask for is never held up. You can quit; it continues the next time.
- With **Name meetings automatically** on, older meetings get a title too. A title you typed always stays.
- If you don't want this on the Meetings screen, choose **Hide**. The button stays in **Settings → Recording**.

## 0.2.0 (24 December 2026)

### New

- **Summaries.** Each meeting gets an overview, key points, decisions and to-dos, written on your Mac. Nothing leaves it. Open a meeting and choose **Summary** or **Transcript**.
- **Choose your summary model** in **AI Models → Summaries**. Download, switch or remove any of them. Without one, everything else works as before.
- **Titles by themselves.** A meeting is named after what was said. A title you typed always stays.
- **Organise** on the Meetings screen: type what you want, such as "Put all client calls in one folder". You see every change first and choose which to apply.
- **My notes** in every meeting, also beside the live words while you record. Type, paste pictures and add links. Notes save by themselves, are encrypted with everything else, and search finds them.
- **Drop audio on the window.** Drop many files or a folder at once. They start right away and show their progress on the Meetings page, without a pop-up. They are transcribed first and then summarised, one after another.
- **AI Models** has a small bar for Speech, Speakers and Summaries, so you don't have to scroll.
- Both automatic steps can be turned off in **Settings → Recording**.

### Known

- Summaries can contain mistakes. Check names, numbers and decisions in the transcript.
- Meetings from before are summarised when you choose **Summarise**, not by themselves.
- Summaries wait while you record and while transcripts are being made, because both need much memory.

## 0.1.7 (23 December 2026)

### New

- **The other people on your calls are recorded.** Before, only your microphone was, so a friend on Discord was missing when you wore headphones. It works with any app that plays sound on your Mac, also Google Meet in a browser, and it does not record your screen.
- You and the people on the call are always kept apart as different speakers, also without a speaker model.
- **Record the other people on calls** in **Settings → Recording** turns this off. While recording, use **Other people on the call**.

### Fixed

- With loudspeakers, what the other person says is not written a second time from your microphone.

### Known

- macOS asks for permission to record the sound of your Mac when you first record, and again after an update. Choose **Allow**.
- Everything your Mac plays is recorded, also music and notifications.
- Calls recorded with an earlier version cannot get the other person's voice back.
- Meeting Desk now needs macOS 14.2 or later.

## 0.1.6 (23 December 2026)

### New

- **Version history keeps every transcription.** When you choose **Transcribe again**, the earlier transcript stays in **Version history** with your edits, and you can restore it. Before, it was replaced for good. If the new transcript is exactly the same, nothing is added.
- Each version shows the speech model and the speaker model that made it, how many speakers it has, and how many passages changed.
- **Show changes** also compares transcripts from two different models, although they divide the meeting into different lines.

### Fixed

- **The app closed without a word** when the macOS password window was cancelled. It now says what is needed and offers **Try Again**.

## 0.1.5 (23 December 2026)

### New

- **SraVaani 1.5**, a speech model made in India for Tamil, Hindi, nine other Indian languages and English. In our tests with computer voices it wrote Tamil and Hindi mixed with English with clearly fewer mistakes than Whisper, and much faster, also while you speak. It keeps English words in English letters. Download it in **AI Models** (540 MB).

### Fixed

- **"This model needs 4.3 GB of memory and 4.0 GB is available"** no longer stops a transcript when macOS can easily make the room. When memory is short, the app first closes its own models that are only waiting.
- **Live words with a large Whisper model**: with SraVaani installed and Tamil or Hindi chosen under **Languages you speak**, live words now come from SraVaani, and your chosen model still writes the final transcript.

### Known

- SraVaani writes no punctuation and no capital letters. It sometimes writes a Tamil sentence in English letters, or a short far-away word in Hindi. Choose your languages under **Languages you speak**, and lines in any other language are flagged to check.

## 0.1.4 (23 December 2026)

### New

- **Languages you speak** in **Settings → Recording**. Choose for example Tamil and English, and the app looks for only those.

### Fixed

- **Sentences in languages nobody spoke**, such as Norwegian or Korean, in meetings that mix Tamil and English. The app now settles on the languages a meeting really uses.
- **Invented text**: what a Whisper model from Handy only guesses at, broken characters and lines without a word are left out.
- **Too many speakers**: short, noisy or echoing pieces of a voice are no longer counted as new people.
- **One long block of text**: the finished transcript starts a new line at each short pause, like the live words, also when one person keeps talking. Every line shows its time.
- The progress no longer stands at 0 % while the languages are being recognised.
- A transcript made before the speaker model was installed says so, and how to get speakers.

### Known

- Whisper still misspells some English words inside Tamil and turns some everyday Tamil into written Tamil.

## 0.1.3 (23 December 2026)

### New

- **FluidVoice's own models work here**: Cohere Transcribe 2, Parakeet and Fluid Parakeet, and Nemotron 3 for telling speakers apart. They appear in **AI Models** under **Already on this Mac**. They need macOS 26 or newer, and Cohere Transcribe 2 also needs a Mac with M3 or newer.
- **Show in Finder** opens the folder of a model. It is in the **…** menu and in the details.
- Earlier versions of a transcript can be seen and brought back.

### Changed

- Clearer icons and speed colours for models, and quicker ways to copy a transcript and to move a meeting to a folder.

### Known

- Cohere Transcribe 2 and Parakeet do not know Hindi or Tamil. Use Whisper Large v3 for those.
- Nemotron 3 needs our own speaker model beside it to recognise a person again in a meeting longer than 29 minutes.

## 0.1.2 (23 December 2026)

### New

- **AI Models** shows speech models that Handy and FluidVoice have already downloaded. **Use Model** starts using one without a download. On the same disk it takes no extra space, and the other app keeps its file.
- **Scan This Mac** looks again.
- **Import Local Model** also accepts speech models in GGUF format.

### Changed

- A calmer, more compact look for models, meetings, folders and the sidebar.

### Fixed

- Speech that a model hears as Urdu is written as Hindi when the meeting may contain Hindi.

- With Parakeet and no speaker model, a transcript was one long block.

### Known

- FluidVoice's Parakeet, Nemotron and Cohere models cannot be used yet. Its Whisper and Qwen models work.

## 0.1.1 (23 December 2026)

First published version.

### New

- Words appear one by one while you speak, about three updates a second, with Nemotron 3.5 or Parakeet Unified.
- Folders, meetings grouped by day, and a quick look when you point at a meeting.
- See where a meeting's recording is saved, and show it in Finder.

### Changed

- **Start Recording** begins at once, without a window in between. The title, microphone and language can be changed while it records.
- Any model can be removed, including the one in use and the last one.
- Without a speaker model, the transcript is divided at pauses instead of being one long passage.

### Fixed

- With Auto-detect, Nemotron wrote English spoken with an Indian accent in Hindi letters. Very short phrases can still be wrong.
- Live words took up to 16 seconds to start after installing.

### Known

- The app is not signed with an Apple Developer ID. macOS warns when it is first opened, and asks for your Mac password so the app can reach its own encryption keys. This happens again after each update.
- Nemotron 3.5 does not understand Tamil. Use Whisper Large v3.

## 0.1.0 (22 December 2026)

Test version, not published.
