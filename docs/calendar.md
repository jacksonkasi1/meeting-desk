# The Calendar of this Mac

The calendar beside the meetings (`features/calendar`) orders what is in the app by day. On request it also lists the events that the Mac's own Calendar has on the chosen day, so that a recording can take the name of one. Related: [security](security.md), [interface design](design.md).

## What a person sees

- **Off until it is asked for.** `Settings.mac_calendar` is off for everybody. It is turned on in **Settings**, **General**, **Show events from your Mac's Calendar**, or with **Show Calendar Events** in the calendar itself. Either way macOS then asks once whether Meeting Desk may read the Calendar.
- Under the meetings of the chosen day stands **From your Calendar**: events without a time first, then by their start, each with its time and its name on at most two lines. An event without a name is an "Untitled event".
- A row that is pointed at or has the keyboard shows one button, **Record with this name**. It starts a recording as Record does and gives the meeting the name of the event, as a name a person typed: no title made from what is said replaces it. There is no such button while something is recorded.
- If macOS refuses, a note says so and leads to System Settings. If the Calendar gives no answer, one line says that it could not be read.

## What is read, and what is not

| | |
|---|---|
| How | EventKit, in `src-tauri/src/mac_calendar.rs`. It answers from what macOS already holds, so it works offline. Accounts a person added to macOS (iCloud, Google, Exchange and others) are in it without anything to do in the app. |
| Sign-in | None. Meeting Desk has no account of any calendar service and makes no network request for this. |
| When | When the calendar shows a day, and again when the window comes back to the front. One day at a time: `calendar_events(fromMs,toMs)` refuses more than 26 hours, and anything while the setting is off. |
| What | Name, start, end and whether it has a time of day. Not the people, the place, the notes or the link of an event. |
| How much | At most 100 events of a day, a name of at most 300 characters on one line. |
| Kept | Nothing. The events are held by the open page and gone when it closes. They are not stored, indexed, logged or given to a model. Only a name a person chose to record under becomes the title of that meeting. |
| Changed | Nothing. The app asks for full access because macOS has no read-only access to events; it never calls anything that writes. |

## macOS

- `Info.plist` has `NSCalendarsFullAccessUsageDescription`. Without it macOS refuses without asking.
- `Entitlements.plist` has `com.apple.security.personal-information.calendars`, which the hardened runtime needs for the Calendar.
- EventKit is linked by `mac_calendar.rs` itself and called through the Objective-C runtime, so no package was added for it.
- The answer of macOS is read with `authorizationStatusForEntityType`. Only full access counts; "write only" and "restricted" are shown as refused.
- A store is made for each request and dropped after it. One that was made before a person allowed the Calendar would go on seeing nothing.

## Commands

`calendar_permission()`, `request_calendar_permission()`: MicPermission, `open_calendar_settings()`, `calendar_events(fromMs,toMs)`: CalendarEvent[]. Only the main window may call them.

## Tests

- `mac_calendar::tests`: the order of a day, names on one line, the bounds, one day at a time. The status of the permission is read, which never asks.
- `tests/ui/calendar.test.tsx`: nothing is read or asked unasked, the events appear once it is turned on and allowed, a recording takes the name of an event and keeps it, a refusal leads to System Settings. `tests/ui/settings.test.tsx`: the switch.
- **Not tested here:** the question of macOS itself, and real events from a real Calendar. They need the built app and a person; see [testing](testing.md).
