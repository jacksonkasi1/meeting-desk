# Calls in other apps

Meeting Desk can offer to record when a call begins, and ask whether to stop when the recorded call ends. Settings, Recording, Calls. Related: [the floating control](floating.md), [security](security.md).

## What a person sees

- **Call in Discord**, with the app's own icon, **Start Notetaker** and a close button: a slim bar in place of the floating control, for 7 seconds. It stays while the pointer is on it. In the main window a small notice says the same.
- Afterwards the offer is **quiet**: the resting control has a violet dot, and its Notetaker button shows the app's icon and "Record Discord call", until the call ends or somebody closed the offer. Each call is offered once. Nothing is recorded before the click.
- **Stop recording?** "The Zoom call has ended." Stop or Keep Recording. It stays until it is answered, the recording ends or a call goes on.
- The main window shows both (`CallNotice`). While another app is in front, the floating control does, also when its resting button is turned off; a quiet offer is not seen then. A dictation goes first.
- Record starts the way the app always does, with permission and problems shown there: in the main window, or in the Notetaker from the floating control.

| Setting (`Settings.call_reminders`) | Default |
|---|---|
| `offer` | On |
| `ask_to_stop` | On |
| `stop_unasked`: stops 20 s after asking, unless the person keeps recording. Only with `ask_to_stop` | Off |

## How a call is noticed

Core Audio tells every app which processes have a microphone open (`crates/audio/src/listeners.rs`). It needs no permission and opens no microphone. Only the bundle identifier is read: no window titles, no page addresses, no sound. A browser is therefore named, but not the site, and any long use of its microphone looks like a call. The icon comes from the installed app (`src-tauri/src/app_icon.rs`). Nothing is stored or logged.

`src-tauri/src/calls.rs` looks every 2 s, and not at all while both switches are off. `crates/engine/src/calls/` decides, without macOS and without a clock of its own:

- Only apps of the list in `apps.rs` count, and only after 4 s, or 10 s for a browser or an app with voice messages, such as WhatsApp. Our own process is left out, so dictation and recordings never count.
- 15 s without the microphone end a call. Shorter is a change of microphone or a reconnection.
- The question about stopping needs a call that was going on when the recording began or began within 5 minutes after, or a later one in the same recording. A meeting in the room is never asked about because of some call an hour later.
- It waits until no call is left. If one begins again, the question is taken back and the 20 s start anew.
- Whoever stops recording during a call is not offered the same call again.
- If macOS does not answer, nothing changes: not knowing is not the end of a call.

Limits: an app that lets go of the microphone while muted looks as if its call had ended after 15 s. That is one reason why nothing stops unasked by default. All pages and apps built on WebKit share one process name, shown as "Safari". For FaceTime macOS holds the microphone itself; that name was not tried.
