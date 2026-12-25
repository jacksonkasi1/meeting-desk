//! Codex, through `codex app-server`: JSON-RPC in lines. Each question is a
//! thread of its own that Codex does not save.

use crate::child::Child;
use crate::folder::Folder;
use crate::provider::{allowance_used, no_answer, signed_out, wanted_more, Teller};
use crate::wording;
use base64::{engine::general_purpose::STANDARD, Engine};
use md_types::*;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::time::{Duration, Instant};

const APP: OnlineApp = OnlineApp::Codex;
const START: Duration = Duration::from_secs(30);
/// Without any sign of life.
const SILENCE: Duration = Duration::from_secs(120);

/// Everything that could reach the Mac or another service.
const OFF: &[&str] = &[
    "shell_tool",
    "unified_exec",
    "apps",
    "plugins",
    "remote_plugin",
    "multi_agent",
    "hooks",
    "js_repl",
    "code_mode",
    "browser_use",
    "computer_use",
    "memories",
    "view_image",
    "image_generation",
    "tool_search",
];

/// What a turn may consist of. Anything else is a tool.
const HARMLESS: &[&str] = &[
    "userMessage",
    "agentMessage",
    "reasoning",
    "plan",
    "contextCompaction",
];

pub struct Codex {
    child: Child,
    pub(crate) folder: String,
    last_id: u64,
    /// For each thread: the tools off, and the person's own MCP servers.
    pub(crate) config: Value,
    /// Ids of the models that can look at pictures.
    seeing: Vec<String>,
    /// The question whether there is a plan, until it is answered.
    account: Option<u64>,
    plan: Option<bool>,
}

fn start(program: &Path) -> Result<Codex> {
    let folder = Folder::new()?;
    let path = folder.path().to_string_lossy().into_owned();
    let args = ["app-server", "--listen", "stdio://"];
    let off = ["shell_tool", "plugins", "apps", "multi_agent"];
    let args = args
        .into_iter()
        .chain(off.iter().flat_map(|f| ["--disable", f]));
    let args: Vec<String> = args.map(String::from).collect();
    let mut codex = Codex {
        child: Child::start(program, &args, folder, "")?,
        folder: path,
        last_id: 0,
        config: Value::Null,
        seeing: vec![],
        account: None,
        plan: None,
    };
    let client = json!({"name": "meeting_desk", "version": env!("CARGO_PKG_VERSION")});
    codex.call(
        "initialize",
        json!({"clientInfo": client, "capabilities": {"experimentalApi": true}}),
    )?;
    codex
        .child
        .send(&json!({"method": "initialized", "params": {}}))?;
    Ok(codex)
}

/// None when nobody is signed in with a ChatGPT plan. The first one is the
/// app's own choice.
pub fn models(program: &Path) -> Result<Option<Vec<OnlineModel>>> {
    let mut codex = start(program)?;
    if !codex.has_plan()? {
        return Ok(None);
    }
    let found = codex.call("model/list", json!({}))?;
    let mut models: Vec<_> = found["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["hidden"] != true)
        .filter_map(|m| {
            let id = m["id"].as_str()?;
            let model = OnlineModel {
                app: APP,
                id: id.into(),
                name: m["displayName"].as_str().unwrap_or(id).into(),
            };
            Some((m["isDefault"] != true, model))
        })
        .collect();
    models.sort_by_key(|(other, _)| *other);
    Ok(Some(models.into_iter().map(|(_, m)| m).collect()))
}

/// An app that does not say what its models take is older than those that take
/// text alone, as its own description of the list has it.
fn takes_pictures(model: &Value) -> bool {
    let kinds = model["inputModalities"].as_array();
    kinds.is_none_or(|kinds| kinds.iter().any(|kind| kind == "image"))
}

fn is_plan(answer: &Value) -> bool {
    answer["account"]["type"] == "chatgpt"
}

impl Codex {
    pub fn new(program: &Path) -> Result<Self> {
        let mut codex = Self::before_plan_is_known(program)?;
        codex.needs_plan(&CancelToken::default())?;
        Ok(codex)
    }

    /// For what takes time to prepare, as the answer takes over a second.
    /// Nothing may be given to it before [`Self::needs_plan`].
    pub(crate) fn before_plan_is_known(program: &Path) -> Result<Self> {
        let mut codex = start(program)?;
        codex.ask_for_plan()?;
        let own = codex.call("config/read", json!({"includeLayers": false}))?;
        let servers = own["config"]["mcp_servers"].as_object();
        let servers: Map<_, _> = servers
            .into_iter()
            .flat_map(|s| s.keys())
            .map(|name| (name.clone(), json!({"enabled": false})))
            .collect();
        let features: Map<_, _> = OFF.iter().map(|f| ((*f).into(), json!(false))).collect();
        codex.config = json!({
            "web_search": "disabled",
            "mcp_servers": servers,
            "features": features,
        });
        Ok(codex)
    }

    /// The answer is waited for in [`Self::needs_plan`].
    pub(crate) fn ask_for_plan(&mut self) -> Result<()> {
        self.plan = None;
        let id = self.request("account/read", json!({"refreshToken": false}))?;
        self.account = Some(id);
        Ok(())
    }

    /// Asks which models take pictures. Without an answer none does, which is
    /// no reason to fail.
    pub fn learn_what_sees(&mut self) {
        let list = self.call("model/list", json!({})).unwrap_or_default();
        let models = list["data"].as_array().into_iter().flatten();
        self.seeing = models
            .filter(|m| takes_pictures(m))
            .filter_map(|m| m["id"].as_str().map(Into::into))
            .collect();
    }

    pub fn sees_pictures(&self, model: &str) -> bool {
        self.seeing.iter().any(|id| id == model)
    }

    /// With a key in place of a plan, each question would cost money.
    pub(crate) fn needs_plan(&mut self, cancel: &CancelToken) -> Result<()> {
        let until = Instant::now() + START;
        while self.plan.is_none() {
            self.next(cancel, until)?;
        }
        match self.plan {
            Some(true) => Ok(()),
            _ => Err(signed_out(APP)),
        }
    }

    /// Only the kind of account is looked at.
    fn has_plan(&mut self) -> Result<bool> {
        let answer = self.call("account/read", json!({"refreshToken": false}))?;
        Ok(is_plan(&answer))
    }

    pub(crate) fn request(&mut self, method: &str, params: Value) -> Result<u64> {
        self.last_id += 1;
        let id = self.last_id;
        self.child
            .send(&json!({"id": id, "method": method, "params": params}))?;
        Ok(id)
    }

    pub(crate) fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.request(method, params)?;
        let until = Instant::now() + START;
        loop {
            let mut message = self.next(&CancelToken::default(), until)?;
            if message["id"] == id {
                return match message.get("error") {
                    Some(_) => Err(no_answer(APP)),
                    None => Ok(message["result"].take()),
                };
            }
        }
    }

    /// The next message that is not a wish of Codex. Those are all refused.
    pub(crate) fn next(&mut self, cancel: &CancelToken, until: Instant) -> Result<Value> {
        loop {
            let message = self.child.next(cancel, until)?;
            if message.get("id").is_none() || message.get("method").is_none() {
                if self.account.is_some_and(|id| message["id"] == id) {
                    self.account = None;
                    self.plan = Some(is_plan(&message["result"]));
                }
                return Ok(message);
            }
            let error = json!({"code": -32601, "message": "Not available"});
            self.child
                .send(&json!({"id": message["id"], "error": error}))?;
        }
    }

    pub fn ask(
        &mut self,
        model: &str,
        prompt: &Prompt,
        teller: &mut Teller,
        cancel: &CancelToken,
    ) -> Result<String> {
        let thread = self.call(
            "thread/start",
            json!({
                "model": model,
                "cwd": self.folder,
                "sandbox": "read-only",
                "approvalPolicy": "never",
                "ephemeral": true,
                "config": self.config,
                "baseInstructions": wording::instructions(prompt),
                "developerInstructions": wording::TEXT_ONLY,
            }),
        )?;
        let thread = thread["thread"]["id"]
            .as_str()
            .ok_or_else(|| no_answer(APP))?;
        let input = input(prompt);
        // The questions are easy for these models, and a person waits.
        let turn = self.request(
            "turn/start",
            json!({"threadId": thread, "input": input, "effort": "low"}),
        )?;
        let live = prompt.grammar.is_none();
        // It may say something before the answer itself: the last one counts.
        let (mut item, mut text) = (String::new(), String::new());
        loop {
            let message = self.next(cancel, Instant::now() + SILENCE)?;
            if message["id"] == turn && message.get("error").is_some() {
                return Err(no_answer(APP));
            }
            let params = &message["params"];
            if params["threadId"].as_str().is_some_and(|id| id != thread) {
                continue;
            }
            match message["method"].as_str().unwrap_or_default() {
                "item/started" | "item/completed" => {
                    let kind = params["item"]["type"].as_str().unwrap_or_default();
                    if !HARMLESS.contains(&kind) {
                        return Err(wanted_more(APP));
                    }
                    if let Some(all) = params["item"]["text"]
                        .as_str()
                        .filter(|t| kind == "agentMessage" && !t.is_empty())
                    {
                        params["item"]["id"]
                            .as_str()
                            .unwrap_or_default()
                            .clone_into(&mut item);
                        all.clone_into(&mut text);
                    }
                }
                "item/agentMessage/delta" => {
                    let id = params["itemId"].as_str().unwrap_or_default();
                    if id != item {
                        id.clone_into(&mut item);
                        text.clear();
                    }
                    text.push_str(params["delta"].as_str().unwrap_or_default());
                    if live {
                        teller.tell(&text);
                    }
                }
                "turn/completed" => {
                    return match params["turn"]["status"].as_str() {
                        Some("completed") => Ok(text),
                        _ => Err(reason(&params["turn"]["error"]["codexErrorInfo"])),
                    };
                }
                _ => {}
            }
        }
    }
}

/// Pictures go from memory, each behind the name the text has for it. The
/// question stays at the end.
fn input(prompt: &Prompt) -> Value {
    let text = |text: &str| json!({"type": "text", "text": text, "text_elements": []});
    let mut parts = vec![];
    for picture in &prompt.pictures {
        let data = STANDARD.encode(&picture.data);
        let url = format!("data:{};base64,{data}", picture.media_type);
        parts.push(text(&picture.label));
        parts.push(json!({"type": "image", "url": url}));
    }
    parts.push(text(&prompt.material));
    Value::Array(parts)
}

fn reason(info: &Value) -> AppError {
    match info.as_str().unwrap_or_default() {
        "unauthorized" => signed_out(APP),
        "contextWindowExceeded" => AppError::new(
            ErrorCode::InvalidInput,
            "This is too long for the chosen model.",
        ),
        "modelNotFound" => AppError::new(
            ErrorCode::Network,
            "Codex does not offer this model any more.",
        )
        .with_action("Choose another model."),
        limit if limit.ends_with("LimitExceeded") || limit == "sessionBudgetExceeded" => {
            allowance_used(APP)
        }
        _ => no_answer(APP),
    }
}
