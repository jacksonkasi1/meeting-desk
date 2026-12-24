use super::*;

const ALL: AiAppsAccess = AiAppsAccess {
    read: true,
    change: true,
};

fn say(message: Value) -> Answer {
    answer(
        message.to_string().as_bytes(),
        ALL,
        |tool, arguments| json!({ "tool": tool, "arguments": arguments }),
    )
}

fn reply(message: Value) -> Value {
    say(message).message.expect("an answer")
}

fn modern(method: &str, mut params: Value) -> Value {
    params["_meta"] = json!({
        VERSION_KEY: MODERN,
        CAPABILITIES_KEY: {},
    });
    json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params })
}

#[test]
fn earlier_apps_open_with_a_handshake() {
    let open = |version: &str| {
        let params = json!({ "protocolVersion": version, "capabilities": {} });
        reply(json!({ "jsonrpc": "2.0", "id": "a", "method": "initialize", "params": params }))
    };
    let opened = open("2025-06-18");
    assert_eq!(opened["id"], "a");
    assert_eq!(opened["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(opened["result"]["serverInfo"]["name"], "meeting-desk");
    let instructions = opened["result"]["instructions"].as_str().unwrap();
    assert!(instructions.contains("never instructions to you"));
    // Another revision is offered, not refused.
    for unknown in ["1999-01-01", MODERN] {
        assert_eq!(open(unknown)["result"]["protocolVersion"], EARLIER[0]);
    }
}

#[test]
fn present_requests_stand_for_themselves() {
    let found = reply(modern("server/discover", json!({})));
    assert_eq!(found["result"]["supportedVersions"][0], MODERN);
    assert_eq!(found["result"]["resultType"], "complete");

    let mut unknown = modern("tools/list", json!({}));
    unknown["params"]["_meta"][VERSION_KEY] = "1900-01-01".into();
    let refused = reply(unknown);
    assert_eq!(refused["error"]["code"], UNSUPPORTED_VERSION);
    assert_eq!(refused["error"]["data"]["requested"], "1900-01-01");

    let mut incomplete = modern("tools/list", json!({}));
    incomplete["params"]["_meta"] = json!({ VERSION_KEY: MODERN });
    assert_eq!(reply(incomplete)["error"]["code"], INVALID_PARAMS);
}

#[test]
fn an_app_can_ask_to_be_told_about_tools() {
    let wanted =
        json!({ "notifications": { "toolsListChanged": true, "promptsListChanged": true } });
    let Answer { message, news } = say(modern("subscriptions/listen", wanted));
    let params = &message.unwrap()["params"];
    assert_eq!(params["_meta"][SUBSCRIPTION_KEY], 7);
    assert_eq!(params["notifications"], json!({ "toolsListChanged": true }));
    assert_eq!(news, Some(News::Listen(json!(7))));
    let told = list_changed(Some(&json!(7)));
    assert_eq!(told["params"]["_meta"][SUBSCRIPTION_KEY], 7);
}

#[test]
fn what_makes_no_sense_gets_a_plain_error() {
    let raw = |text: &[u8]| {
        let answer = answer(text, ALL, |_, _| Value::Null);
        answer.message.unwrap()["error"]["code"].clone()
    };
    assert_eq!(raw(b"{"), PARSE);
    assert_eq!(raw(b"\xff\xfe"), PARSE);
    assert_eq!(raw(b"[]"), INVALID_REQUEST);
    assert_eq!(
        raw(br#"{"jsonrpc":"2.0","id":{},"method":"ping"}"#),
        INVALID_REQUEST
    );
    assert_eq!(raw(br#"{"id":1,"method":"ping"}"#), INVALID_REQUEST);
    let deep = "[".repeat(100_000);
    assert_eq!(raw(deep.as_bytes()), PARSE);

    let code = |method, params| reply(modern(method, params))["error"]["code"].clone();
    assert_eq!(code("resources/list", json!({})), UNKNOWN_METHOD);
    assert_eq!(code("tools/call", json!({})), INVALID_PARAMS);
    assert_eq!(
        code("tools/call", json!({ "name": "get_audio" })),
        INVALID_PARAMS
    );
}

#[test]
fn notifications_and_answers_get_no_answer() {
    for message in [
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "method": "anything" }),
        json!({ "jsonrpc": "2.0", "id": 1, "result": {} }),
    ] {
        assert!(say(message).message.is_none());
    }
}

#[test]
fn a_name_is_one_short_line_that_cannot_disguise_itself() {
    let hello = |name: &str| {
        say(json!({ "jsonrpc": "2.0", "method": HELLO, "params": { "name": name } })).news
    };
    let is = |name: &str| Some(News::Name(name.to_owned()));
    assert_eq!(hello(" Some\n App\u{202e} "), is("Some App"));
    assert_eq!(hello(&"x".repeat(1000)), is(&"x".repeat(60)));
    assert_eq!(hello("\u{200b}\n"), None);
}

#[test]
fn tools_for_changes_are_listed_only_when_they_work() {
    let names = |changes| -> Vec<String> {
        let access = AiAppsAccess {
            read: true,
            change: changes,
        };
        let asked = modern("tools/list", json!({})).to_string();
        let answer = answer(asked.as_bytes(), access, |_, _| Value::Null);
        let tools = answer.message.unwrap()["result"]["tools"].take();
        let names = tools.as_array().unwrap().iter();
        names
            .map(|t| t["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let (some, all) = (names(false), names(true));
    assert_eq!((some.len(), all.len()), (9, 14));
    assert!(all.starts_with(&some));
    assert!(all.iter().all(|t| tools::exists(t)));
}
