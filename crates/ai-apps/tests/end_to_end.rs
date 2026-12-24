//! An AI app, the real helper program, the socket and a temporary store.

mod support;

use md_types::*;
use serde_json::{json, Value};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use support::*;

const NO_ID: &str = "00000000-0000-4000-8000-000000000000";

fn ids(list: &Value) -> Vec<String> {
    let meetings = list["meetings"].as_array().unwrap().iter();
    meetings
        .map(|m| m["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn nothing_can_be_reached_until_a_person_allows_it() {
    let w = World::new();
    w.meeting("Budget", &["Hello"]);
    let mut helper = w.helper();
    assert!(!w.apps.socket().exists());
    let refused = helper.open("Test");
    let text = refused["error"]["message"].as_str().unwrap();
    assert!(text.contains("open Meeting Desk"), "{text}");
    assert!(helper
        .refused("list_meetings", json!({}))
        .contains("open Meeting Desk"));

    // Changing alone opens nothing.
    let change = AiAppsAccess {
        read: false,
        change: true,
    };
    w.apps.apply(change).unwrap();
    assert!(!w.apps.socket().exists());

    // The same helper works once access is on.
    w.apps.apply(READ).unwrap();
    assert_eq!(helper.get("list_meetings", json!({}))["total"], 1);
}

#[test]
fn only_this_user_can_open_the_socket() {
    let w = World::new();
    w.apps.apply(READ).unwrap();
    let mode = |path: &std::path::Path| path.metadata().unwrap().permissions().mode() & 0o777;
    let socket = w.apps.socket();
    assert!(socket.metadata().unwrap().file_type().is_socket());
    assert_eq!(mode(&socket), 0o600);
    assert_eq!(mode(socket.parent().unwrap()), 0o700);
    // What a crash left behind is no obstacle.
    w.apps.apply(OFF).unwrap();
    assert!(!socket.exists());
    drop(std::os::unix::net::UnixListener::bind(&socket).unwrap());
    w.apps.apply(READ).unwrap();
    assert!(UnixStream::connect(&socket).is_ok());
}

#[test]
fn an_app_can_read_meetings() {
    let w = World::new();
    let store = &w.desk.store;
    let budget = w.meeting(
        "Budget",
        &["We need more money", "How much?", "Ten thousand"],
    );
    let hiring = w.meeting("Hiring", &["Two candidates"]);
    let folder = store.create_folder("Finance").unwrap();
    store.set_meeting_folder(&budget, Some(&folder.id)).unwrap();
    let speaker = store.transcript(&budget).unwrap().speakers[0].id.clone();
    store.rename_speaker(&speaker, "Asha").unwrap();
    md_ai_apps::append_note(store, &budget, "Ask the bank").unwrap();
    w.apps.apply(READ).unwrap();

    let mut app = w.helper();
    let opened = app.open("Test App");
    assert_eq!(opened["result"]["protocolVersion"], "2025-11-25");
    w.wait_for(|apps| matches!(apps, [one] if one.name.as_deref() == Some("Test App")));
    assert_eq!(
        app.ask("ping", json!({}))["result"]["resultType"],
        "complete"
    );

    let folders = app.get("list_folders", json!({}));
    assert_eq!(
        folders["folders"],
        json!([{ "id": folder.id, "name": "Finance", "meetings": 1 }])
    );

    let first = app.get("list_meetings", json!({ "limit": 1 }));
    assert_eq!(
        (ids(&first), &first["next_offset"]),
        (vec![hiring.clone()], &json!(1))
    );
    let second = app.get("list_meetings", json!({ "limit": 1, "offset": 1 }));
    assert_eq!(
        (ids(&second), &second["next_offset"]),
        (vec![budget.clone()], &Value::Null)
    );
    let inside = app.get("list_meetings", json!({ "folder_id": folder.id }));
    assert_eq!(ids(&inside), std::slice::from_ref(&budget));
    let day = &first["meetings"][0]["date"].as_str().unwrap()[..10];
    let today = app.get("list_meetings", json!({ "from": day, "to": day }));
    assert_eq!(ids(&today).len(), 2);
    let before = app.get("list_meetings", json!({ "to": "2020-01-01" }));
    assert_eq!(before["total"], 0);

    let about = app.get("get_meeting", json!({ "meeting_id": budget }));
    assert_eq!(about["folder"], "Finance");
    assert_eq!(about["notes"], "Ask the bank");
    assert!(about["people"].as_array().unwrap().contains(&json!("Asha")));

    let part = app.get(
        "get_transcript",
        json!({ "meeting_id": budget, "limit": 2 }),
    );
    assert_eq!(part["total"], 3);
    let said = json!({ "start": "0:00:00", "speaker": "Asha", "text": "We need more money" });
    assert_eq!(part["passages"][0], said);
    let rest = app.get(
        "get_transcript",
        json!({ "meeting_id": budget, "offset": part["next_offset"] }),
    );
    assert_eq!(rest["passages"][0]["text"], "Ten thousand");
    assert_eq!(rest["next_offset"], Value::Null);

    let found = app.get("search", json!({ "query": "TEN thousand" }));
    assert_eq!(ids(&found), std::slice::from_ref(&budget));
    assert_eq!(found["meetings"][0]["excerpt"], "Ten thousand");
    let people = app.get("list_people", json!({}));
    assert_eq!(people["people"], json!([{ "name": "Asha", "meetings": 1 }]));

    let whole = app.get("export_meeting", json!({ "meeting_id": budget }));
    let whole = whole["markdown"].as_str().unwrap().to_owned();
    assert!(
        whole.starts_with("# Budget\n") && whole.contains("**Asha** 0:00:00\nWe need more money")
    );
    let start = app.get(
        "export_meeting",
        json!({ "meeting_id": budget, "limit": 10 }),
    );
    let next = json!({ "meeting_id": budget, "offset": start["next_offset"] });
    let rest = app.get("export_meeting", next);
    let joined = [&start, &rest].map(|p| p["markdown"].as_str().unwrap().to_owned());
    assert_eq!(joined.concat(), whole);
}

#[test]
fn words_of_a_running_recording_can_be_read() {
    let w = World::new();
    let id = w.meeting("Now", &[]);
    w.apps.apply(READ).unwrap();
    let mut app = w.helper();
    assert!(app
        .refused("live_transcript", json!({}))
        .contains("Nothing is being recorded"));
    let line = LiveLine {
        id: 1,
        start_ms: 61_000,
        text: "Shall we begin".into(),
        settled: false,
        speaker: Some(LiveSpeaker::Voice { number: 2 }),
    };
    *w.desk.live.lock().unwrap() = Some(LiveTranscript {
        meeting_id: id,
        state: LiveState::On,
        message: None,
        lines: vec![line],
    });
    let live = app.get("live_transcript", json!({}));
    let said = json!({ "start": "0:01:01", "speaker": "Voice 2", "text": "Shall we begin", "still_being_said": true });
    assert_eq!(live["lines"], json!([said]));
}

#[test]
fn a_meeting_in_the_trash_shows_up_only_there() {
    let w = World::new();
    let id = w.meeting("Secret plan", &["Nobody may know"]);
    let speaker = w.desk.store.transcript(&id).unwrap().speakers[0].id.clone();
    w.desk.store.rename_speaker(&speaker, "Asha").unwrap();
    w.desk.store.trash_meeting(&id).unwrap();
    w.apps.apply(CHANGE).unwrap();
    let mut app = w.helper();
    assert_eq!(
        ids(&app.get("list_trash", json!({}))),
        std::slice::from_ref(&id)
    );
    assert_eq!(app.get("list_meetings", json!({}))["total"], 0);
    assert_eq!(app.get("search", json!({ "query": "nobody" }))["total"], 0);
    assert_eq!(app.get("list_people", json!({}))["total"], 0);
    let one = json!({ "meeting_id": id });
    for tool in [
        "get_meeting",
        "get_transcript",
        "export_meeting",
        "trash_meeting",
    ] {
        assert_eq!(
            app.refused(tool, one.clone()),
            "There is no meeting with this id."
        );
    }
    let rename = json!({ "meeting_id": id, "title": "New" });
    assert_eq!(
        app.refused("rename_meeting", rename),
        "There is no meeting with this id."
    );
}

#[test]
fn changes_need_the_second_switch() {
    let w = World::new();
    let store = &w.desk.store;
    let id = w.meeting("Budget", &["Hello"]);
    w.apps.apply(READ).unwrap();
    let mut app = w.helper();
    app.open("Test");
    assert!(!app.tools().iter().any(|t| t == "add_note"));
    let one = json!({ "meeting_id": id });
    let with = |name: &str, value: Value| {
        let mut arguments = one.clone();
        arguments[name] = value;
        arguments
    };
    for (tool, arguments) in [
        ("create_folder", json!({ "name": "Finance" })),
        ("move_meeting", with("folder_id", Value::Null)),
        ("rename_meeting", with("title", "Other".into())),
        ("add_note", with("text", "Words".into())),
        ("trash_meeting", one.clone()),
    ] {
        let why = app.refused(tool, arguments);
        assert!(why.contains("Let AI apps make changes"), "{tool}: {why}");
    }
    assert!(store.folders().unwrap().is_empty());
    assert_eq!(store.meeting(&id).unwrap().title, "Budget");

    // An app that is connected learns about the switch.
    w.apps.apply(CHANGE).unwrap();
    assert_eq!(app.read()["method"], "notifications/tools/list_changed");
    assert!(app.tools().iter().any(|t| t == "add_note"));

    let folder = app.get("create_folder", json!({ "name": "Finance" }))["id"].clone();
    app.get("move_meeting", with("folder_id", folder.clone()));
    app.get("rename_meeting", with("title", "Plan".into()));
    app.get(
        "add_note",
        with("text", "First line\n\nSecond\u{7} line".into()),
    );
    app.get("add_note", with("text", "Third".into()));
    let meeting = store.meeting(&id).unwrap();
    assert_eq!(meeting.title, "Plan");
    assert_eq!(meeting.folder_id.as_deref(), folder.as_str());
    let notes = store.notes_blocks(&id).unwrap();
    assert_eq!(notes, ["First line", "Second line", "Third"]);
    // Leaving the folder out is a mistake, not a wish.
    assert!(app
        .refused("move_meeting", one.clone())
        .contains("folder_id"));
    app.get("move_meeting", with("folder_id", Value::Null));
    assert_eq!(store.meeting(&id).unwrap().folder_id, None);
    app.get("trash_meeting", one);
    assert_eq!(store.trash().unwrap().len(), 1);
}

#[test]
fn switching_off_ends_every_connection_at_once() {
    let w = World::new();
    w.meeting("Budget", &["Hello"]);
    w.apps.apply(CHANGE).unwrap();
    let mut apps = [w.helper(), w.helper()];
    for app in &mut apps {
        app.open("Test");
    }
    // Also one that does not use the helper.
    let raw = UnixStream::connect(w.apps.socket()).unwrap();
    w.wait_for(|apps| apps.len() == 3);

    w.apps.apply(OFF).unwrap();
    assert!(w.apps.connected().is_empty());
    assert!(UnixStream::connect(w.apps.socket()).is_err());
    let read = std::io::Read::read(&mut &raw, &mut [0; 8]);
    assert!(matches!(read, Ok(0) | Err(_)));
    for app in &mut apps {
        assert!(app
            .refused("list_meetings", json!({}))
            .contains("open Meeting Desk"));
    }

    // Switched on again, the same helpers go on, without the second switch.
    w.apps.apply(READ).unwrap();
    for app in &mut apps {
        assert_eq!(app.get("list_meetings", json!({}))["total"], 1);
        assert!(!app.tools().iter().any(|t| t == "trash_meeting"));
    }
    w.wait_for(|apps| apps.len() == 2 && apps.iter().all(|a| a.name.as_deref() == Some("Test")));
}

#[test]
fn a_subscriber_of_the_present_revision_is_told_about_tools() {
    let w = World::new();
    w.apps.apply(READ).unwrap();
    let mut app = w.helper();
    app.write(
        &json!({ "jsonrpc": "2.0", "id": "tools", "method": "subscriptions/listen", "params": {
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {},
                "io.modelcontextprotocol/clientInfo": { "name": "new", "title": "New App" },
            },
            "notifications": { "toolsListChanged": true },
        } })
        .to_string(),
    );
    assert_eq!(
        app.read()["method"],
        "notifications/subscriptions/acknowledged"
    );
    w.wait_for(|apps| matches!(apps, [one] if one.name.as_deref() == Some("New App")));
    w.apps.apply(CHANGE).unwrap();
    let told = app.read();
    assert_eq!(told["method"], "notifications/tools/list_changed");
    assert_eq!(
        told["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"],
        "tools"
    );
}

#[test]
fn oversized_and_malformed_input_does_no_harm() {
    let w = World::new();
    let id = w.meeting("Budget", &["Hello"]);
    w.apps.apply(CHANGE).unwrap();
    let mut app = w.helper();
    for (text, code) in [
        ("{\"jsonrpc\":".to_owned(), -32700),
        ("[]".into(), -32600),
        ("[".repeat(100_000), -32700),
        (
            format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":1,\"x\":\"{}\"}}",
                "x".repeat(300_000)
            ),
            -32600,
        ),
    ] {
        app.write(&text);
        assert_eq!(app.read()["error"]["code"], code);
    }
    app.write("");

    let unknown = json!({ "meeting_id": NO_ID });
    assert_eq!(
        app.refused("get_meeting", unknown),
        "There is no meeting with this id."
    );
    let odd = json!({ "meeting_id": "../../etc" });
    assert_eq!(
        app.refused("get_meeting", odd),
        "This is not an id from Meeting Desk."
    );
    let folder = json!({ "folder_id": NO_ID });
    assert_eq!(
        app.refused("list_meetings", folder),
        "There is no folder with this id."
    );
    assert!(app
        .refused("list_meetings", json!({ "from": "yesterday" }))
        .contains("YYYY-MM-DD"));
    assert!(app
        .refused("list_meetings", json!({ "limit": -1 }))
        .contains("arguments"));
    assert!(app
        .refused("list_meetings", json!({ "audio": true }))
        .contains("arguments"));
    assert!(app
        .refused("search", json!({ "query": " " }))
        .contains("query"));
    assert!(app
        .refused("search", json!({ "query": "x".repeat(201) }))
        .contains("query"));
    let long = json!({ "meeting_id": id, "text": "x".repeat(20_001) });
    assert!(app.refused("add_note", long).contains("20,000"));
    let blank = json!({ "meeting_id": id, "title": "  " });
    app.refused("rename_meeting", blank);
    let no_tool = app.ask("tools/call", json!({ "name": "get_audio" }));
    assert_eq!(no_tool["error"]["code"], -32602);

    // Past the helper, too much input ends the connection.
    let raw = UnixStream::connect(w.apps.socket()).unwrap();
    let mut writer = raw.try_clone().unwrap();
    let writing = std::thread::spawn(move || {
        let _ = std::io::Write::write_all(&mut writer, &[b'x'; 400_000]);
        let _ = std::io::Write::write_all(&mut writer, b"\n");
    });
    let mut said = String::new();
    let _ = std::io::Read::read_to_string(&mut &raw, &mut said);
    writing.join().unwrap();
    assert!(said.contains("too long"), "{said}");

    assert_eq!(app.get("list_meetings", json!({}))["total"], 1);
}

#[test]
fn long_transcripts_come_in_parts_of_limited_size() {
    let w = World::new();
    let long = "\"wörd\" ".repeat(3000);
    let said = vec![long.as_str(); 10];
    let id = w.meeting("Long", &said);
    w.apps.apply(READ).unwrap();
    let mut app = w.helper();
    let (mut offset, mut passages) = (json!(0), 0);
    while !offset.is_null() {
        let part = app.get(
            "get_transcript",
            json!({ "meeting_id": id, "offset": offset }),
        );
        assert!(part.to_string().chars().count() < 100_000);
        passages += part["passages"].as_array().unwrap().len();
        offset = part["next_offset"].clone();
    }
    assert_eq!(passages, 10);
    let past = app.get("get_transcript", json!({ "meeting_id": id, "offset": 99 }));
    assert_eq!(
        (&past["passages"], &past["next_offset"]),
        (&json!([]), &Value::Null)
    );
}

#[test]
fn there_is_room_for_a_limited_number_of_apps() {
    let w = World::new();
    w.apps.apply(READ).unwrap();
    let open: Vec<_> = (0..16)
        .map(|_| UnixStream::connect(w.apps.socket()).unwrap())
        .collect();
    w.wait_for(|apps| apps.len() == 16);
    assert!(w
        .helper()
        .refused("list_meetings", json!({}))
        .contains("open Meeting Desk"));
    drop(open);
    w.wait_for(|apps| apps.is_empty());
    assert_eq!(w.helper().get("list_meetings", json!({}))["total"], 0);
}

#[test]
fn what_was_asked_is_answered_before_the_helper_ends() {
    let w = World::new();
    w.apps.apply(READ).unwrap();
    let mut app = w.helper();
    app.write(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#);
    let said = app.end();
    assert_eq!(said.len(), 1);
    assert_eq!(said[0]["id"], 1);
    w.wait_for(|apps| apps.is_empty());
}
