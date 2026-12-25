//! With small scripts in place of the makers' programs: nothing is sent.

use crate::provider::Online;
use crate::{antigravity, codex, wording};
use md_types::*;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn script(dir: &tempfile::TempDir, body: &str) -> PathBuf {
    let path = dir.path().join("program");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, PermissionsExt::from_mode(0o700)).unwrap();
    path
}

fn prompt(grammar: Option<&str>) -> Prompt {
    Prompt {
        instructions: "Answer.".into(),
        material: "When is it due?".into(),
        grammar: grammar.map(Into::into),
        max_tokens: 100,
        pictures: vec![],
    }
}

fn online(app: OnlineApp, program: PathBuf) -> Online {
    let model = OnlineModel {
        app,
        id: "some-model".into(),
        name: "Some Model".into(),
    };
    Online::new(&model, program)
}

/// Answers by the method in each line, and notes the lines in `$0.log`.
fn codex_like(dir: &tempfile::TempDir, account: &str, turn: &str) -> PathBuf {
    script(
        dir,
        &format!(
            r#"while IFS= read -r line; do
  printf '%s\n' "$line" >> "$0.log"
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case "$line" in
    *'"initialize"'*) echo "{{\"id\":$id,\"result\":{{}}}}";;
    *account/read*) echo "{{\"id\":$id,\"result\":{{\"account\":{account}}}}}";;
    *config/read*) echo "{{\"id\":$id,\"result\":{{\"config\":{{\"mcp_servers\":{{\"mail\":{{}}}}}}}}}}";;
    *model/list*) echo "{{\"id\":$id,\"result\":{{\"data\":[{{\"id\":\"a\",\"displayName\":\"A\",\"inputModalities\":[\"text\"]}},{{\"id\":\"some-model\",\"hidden\":true,\"inputModalities\":[\"text\",\"image\"]}},{{\"id\":\"h\",\"hidden\":true}},{{\"id\":\"b\",\"displayName\":\"B\",\"isDefault\":true}}]}}}}";;
    *thread/start*) echo "{{\"id\":$id,\"result\":{{\"thread\":{{\"id\":\"t\"}}}}}}";;
    *turn/start*) {turn};;
  esac
done"#
        ),
    )
}

const PLAN: &str = r#"{\"type\":\"chatgpt\"}"#;

#[test]
fn codex_answers_while_it_writes_with_everything_else_off() {
    let dir = tempfile::tempdir().unwrap();
    let turn = r#"echo '{"id":99,"method":"item/tool/call","params":{}}'
echo '{"method":"item/agentMessage/delta","params":{"threadId":"t","itemId":"1","delta":"One moment"}}'
echo '{"method":"item/agentMessage/delta","params":{"threadId":"t","itemId":"2","delta":"On "}}'
echo '{"method":"item/completed","params":{"threadId":"t","item":{"id":"2","type":"agentMessage","text":"On Friday."}}}'
echo '{"method":"turn/completed","params":{"threadId":"t","turn":{"status":"completed"}}}'"#;
    let program = codex_like(&dir, PLAN, turn);
    let mut model = online(OnlineApp::Codex, program.clone());
    let mut seen = vec![];
    let text = model
        .generate_live(
            &prompt(None),
            &mut |t| seen.push(t.to_owned()),
            &CancelToken::default(),
        )
        .unwrap();
    assert_eq!(text, "On Friday.");
    assert_eq!(seen.last().unwrap(), "On Friday.");
    // The second question needs no new start.
    model
        .generate(&prompt(None), &CancelToken::default())
        .unwrap();
    drop(model);

    let log = std::fs::read_to_string(program.with_extension("log")).unwrap();
    assert_eq!(log.matches("\"initialize\"").count(), 1);
    assert_eq!(log.matches("thread/start").count(), 2);
    for part in [
        r#""ephemeral":true"#,
        r#""sandbox":"read-only""#,
        r#""web_search":"disabled""#,
        r#""mail":{"enabled":false}"#,
        r#""shell_tool":false"#,
        r#""model":"some-model""#,
        r#""code":-32601"#,
    ] {
        assert!(log.contains(part), "{part}");
    }
}

#[test]
fn codex_offers_its_models_only_with_a_plan() {
    let dir = tempfile::tempdir().unwrap();
    let program = codex_like(&dir, PLAN, "true");
    let models = codex::models(&program).unwrap().unwrap();
    let names: Vec<_> = models.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["B", "A"], "its own choice first, no hidden one");

    let program = codex_like(&dir, r#"{\"type\":\"apiKey\"}"#, "true");
    assert_eq!(codex::models(&program).unwrap(), None);
    let failed = online(OnlineApp::Codex, program).load().unwrap_err();
    assert!(failed.message.contains("signed out"));
}

const DONE: &str = r#"echo '{"method":"item/completed","params":{"threadId":"t","item":{"id":"2","type":"agentMessage","text":"A plan."}}}'
echo '{"method":"turn/completed","params":{"threadId":"t","turn":{"status":"completed"}}}'"#;

fn with_pictures(sizes: &[usize]) -> Prompt {
    let picture = |(i, size): (usize, &usize)| PromptPicture {
        label: format!("[{}]", i + 1),
        media_type: "image/png".into(),
        data: vec![0; *size],
    };
    Prompt {
        pictures: sizes.iter().enumerate().map(picture).collect(),
        ..prompt(None)
    }
}

#[test]
fn codex_gets_pictures_from_memory_with_their_names() {
    let dir = tempfile::tempdir().unwrap();
    let program = codex_like(&dir, PLAN, DONE);
    let mut model = online(OnlineApp::Codex, program.clone());
    assert!(!model.sees_pictures(), "not known yet");
    model.load().unwrap();
    assert!(model.sees_pictures());
    let text = model.generate(&with_pictures(&[3, 6]), &CancelToken::default());
    assert_eq!(text.unwrap(), "A plan.");
    drop(model);
    let log = std::fs::read_to_string(program.with_extension("log")).unwrap();
    let turn = log.lines().find(|l| l.contains("turn/start")).unwrap();
    let turn: serde_json::Value = serde_json::from_str(turn).unwrap();
    let text = |t: &str| serde_json::json!({"type": "text", "text": t, "text_elements": []});
    let image = |data: &str| {
        let url = format!("data:image/png;base64,{data}");
        serde_json::json!({"type": "image", "url": url})
    };
    assert_eq!(
        turn["params"]["input"],
        serde_json::json!([
            text("[1]"),
            image("AAAA"),
            text("[2]"),
            image("AAAAAAAA"),
            text("When is it due?"),
        ])
    );
}

#[test]
fn pictures_have_a_limit_and_are_never_dropped_in_silence() {
    let dir = tempfile::tempdir().unwrap();
    let program = codex_like(&dir, PLAN, DONE);
    let ask = |model: &mut Online, sizes: &[usize]| {
        let result = model.generate(&with_pictures(sizes), &CancelToken::default());
        result.map_err(|e| e.code)
    };
    let mut model = online(OnlineApp::Codex, program.clone());
    let refused = Err(ErrorCode::InvalidInput);
    assert_eq!(ask(&mut model, &[1; MOST_PICTURES + 1]), refused);
    assert_eq!(ask(&mut model, &[MOST_PICTURE_BYTES as usize + 1]), refused);

    // One that says it takes text only.
    let blind = OnlineModel {
        app: OnlineApp::Codex,
        id: "a".into(),
        name: "A".into(),
    };
    let mut model = Online::new(&blind, program.clone());
    assert_eq!(ask(&mut model, &[1]), refused);
    assert!(!model.sees_pictures());
    let log = std::fs::read_to_string(program.with_extension("log")).unwrap();
    assert!(!log.contains("turn/start"), "nothing was sent");

    let program = agy_like(&dir, "exit 1");
    let mut model = online(OnlineApp::Antigravity, program);
    assert_eq!(ask(&mut model, &[1]), refused);
    assert!(wording::size(&with_pictures(&[1])) > PICTURE_TOKENS);
}

#[test]
fn a_tool_and_a_used_up_allowance_end_the_answer() {
    let dir = tempfile::tempdir().unwrap();
    let ask = |turn: &str| {
        let mut model = online(OnlineApp::Codex, codex_like(&dir, PLAN, turn));
        let failed = model.generate(&prompt(None), &CancelToken::default());
        assert_eq!(model.health(), Health::Unloaded);
        failed.unwrap_err()
    };
    let tool = ask(
        r#"echo '{"method":"item/started","params":{"threadId":"t","item":{"type":"commandExecution"}}}'"#,
    );
    assert_eq!(tool.code, ErrorCode::InvalidState);
    let used = ask(
        r#"echo '{"method":"turn/completed","params":{"threadId":"t","turn":{"status":"failed","error":{"message":"secret","codexErrorInfo":"usageLimitExceeded"}}}}'"#,
    );
    assert!(used.message.contains("allowance"));
    assert!(!format!("{used:?}").contains("secret"));
}

#[test]
fn a_stopped_question_ends_the_program_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let program = codex_like(&dir, PLAN, r#"echo $$ > "$0.pid"; sleep 60"#);
    let mut model = online(OnlineApp::Codex, program.clone());
    let cancel = CancelToken::default();
    let began = Instant::now();
    std::thread::scope(|scope| {
        let stop = cancel.clone();
        let pid = program.with_extension("pid");
        scope.spawn(move || {
            while !pid.exists() && began.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(20));
            }
            stop.cancel();
        });
        let failed = model.generate(&prompt(None), &cancel).unwrap_err();
        assert_eq!(failed.code, ErrorCode::Cancelled);
    });
    assert!(began.elapsed() < Duration::from_secs(15));
    let pid = std::fs::read_to_string(program.with_extension("pid")).unwrap();
    let pid: i32 = pid.trim().parse().unwrap();
    // SAFETY: signal 0 only asks whether the process exists.
    assert_ne!(unsafe { libc::kill(pid, 0) }, 0);
}

/// Notes its folder, so that a test can see that it is gone.
fn agy_like(dir: &tempfile::TempDir, answer: &str) -> PathBuf {
    script(
        dir,
        &format!(
            r#"case "$1" in
  login) exit 0;;
  models) echo "Fetching"; printf 'x-high\tX (High)\nx-medium\tX (Medium)\n'; exit 0;;
esac
pwd >> "$0.folders"; printf '%s\n' "$@" >> "$0.args"
cat .agents/hooks.json >> "$0.hooks"
echo '{{"event":"init"}}'
IFS= read -r line || exit 0
printf '%s\n' "$line" >> "$0.log"
{answer}"#
        ),
    )
}

#[test]
fn antigravity_answers_each_question_in_a_folder_that_goes() {
    let dir = tempfile::tempdir().unwrap();
    let program = agy_like(
        &dir,
        r#"echo '{"event":"step_update","step_update":{"step_type":"agent_response","text_delta":"On "}}'
printf '%s\n' '{"event":"result","result":{"status":"SUCCESS","response":"```json\n{\"day\": \"Friday\"}\n```\n"}}'"#,
    );
    let mut model = online(OnlineApp::Antigravity, program.clone());
    let form = "root ::= \"{\\\"day\\\": \\\"\" word \"\\\"}\"";
    for _ in 0..2 {
        let text = model.generate(&prompt(Some(form)), &CancelToken::default());
        assert_eq!(text.unwrap(), r#"{"day": "Friday"}"#);
    }
    drop(model);
    let read = |end: &str| std::fs::read_to_string(program.with_extension(end)).unwrap();
    assert!(read("hooks").contains("deny"));
    let args = read("args");
    assert!(
        args.contains("--sandbox") && !args.contains("due"),
        "only through its input"
    );
    assert!(read("log").contains("When is it due?"));
    for folder in read("folders").lines() {
        assert!(!PathBuf::from(folder).exists());
    }
}

#[test]
fn antigravity_is_ended_when_it_reaches_for_a_tool() {
    let dir = tempfile::tempdir().unwrap();
    let program = agy_like(
        &dir,
        r#"echo '{"event":"step_update","step_update":{"step_type":"tool","tool_name":"run_command"}}'; sleep 60"#,
    );
    let began = Instant::now();
    let failed = online(OnlineApp::Antigravity, program.clone())
        .generate(&prompt(None), &CancelToken::default())
        .unwrap_err();
    assert_eq!(failed.code, ErrorCode::InvalidState);
    assert!(began.elapsed() < Duration::from_secs(20));

    let models = antigravity::models(&program, Duration::from_secs(5))
        .unwrap()
        .unwrap();
    assert_eq!(models[0].id, "x-medium");
    assert_eq!(models.len(), 2);
}

#[test]
fn answers_are_cleaned_and_other_scripts_count_for_more() {
    let form = prompt(Some("root ::= \"{\\\"a\\\": \" n \"}\""));
    assert_eq!(
        wording::answer("Here: {\"a\": 1} Done.", &form),
        "{\"a\": 1}"
    );
    assert_eq!(
        wording::answer(" {x} and more ", &prompt(None)),
        "{x} and more"
    );
    assert!(wording::instructions(&form).contains("GBNF"));
    assert!(wording::tokens("வணக்கம்") > wording::tokens("welcome"));
}
