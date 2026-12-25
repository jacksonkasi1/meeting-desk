//! Requests to a voice service. Neither the key nor anything of a request or
//! an answer is logged or put in an error.

use super::LONGEST_KEY;
use md_types::*;
use serde_json::Value;
use std::sync::mpsc;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::Agent;
use zeroize::Zeroizing;

/// An answer for 30 seconds of speech is far smaller.
const LONGEST_ANSWER: u64 = 4 * 1024 * 1024;
/// How soon a person who cancels is let go.
const NOTICE_CANCEL: Duration = Duration::from_millis(30);

pub struct Http {
    agent: Agent,
    home: String,
    pub service: VoiceService,
    authorization: Zeroizing<String>,
}

pub struct Answer {
    pub status: u16,
    /// Null if it cannot be read.
    pub body: Value,
}

/// What is sent. The body is kept so that it can be sent once more.
pub struct Post {
    pub path: &'static str,
    pub query: Vec<(&'static str, String)>,
    pub content_type: String,
    pub body: Zeroizing<Vec<u8>>,
}

impl Http {
    pub fn new(home: &str, service: VoiceService, key: &str) -> Result<Self> {
        let key = key.trim();
        // Anything else could not be sent, and is surely not a key.
        if key.is_empty() || key.len() > LONGEST_KEY || !key.chars().all(|c| c.is_ascii_graphic()) {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                format!("This is not a key of {}.", service.name()),
            )
            .with_action("Copy the whole key once more and paste it here."));
        }
        let scheme = match service {
            VoiceService::Deepgram => "Token",
            _ => "Bearer",
        };
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let agent = Agent::config_builder()
            .https_only(home.starts_with("https:"))
            .tls_config(tls)
            // The body of a refusal says why.
            .http_status_as_error(false)
            // Sound and key go to this address and no other.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .user_agent("speech-to-text")
            .timeout_resolve(Some(Duration::from_secs(10)))
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_send_body(Some(Duration::from_secs(30)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(Duration::from_secs(20)))
            .build()
            .new_agent();
        Ok(Self {
            agent,
            home: home.to_owned(),
            service,
            authorization: Zeroizing::new(format!("{scheme} {key}")),
        })
    }

    pub fn get(&self, path: &str) -> Result<Answer> {
        let ask = || {
            let request = self.agent.get(format!("{}{path}", self.home));
            read(
                request
                    .header("Authorization", self.authorization.as_str())
                    .call(),
            )
        };
        ask()
            .or_else(|error| if is_cut(&error) { ask() } else { Err(error) })
            .map_err(|_| no_internet(self.service))
    }

    /// Returns as soon as the person cancels. What was already sent cannot be
    /// taken back; its answer is dropped.
    pub fn post(&self, post: Post, cancel: &CancelToken) -> Result<Answer> {
        cancel.check()?;
        let (tell, answer) = mpsc::sync_channel(1);
        let (agent, home) = (self.agent.clone(), self.home.clone());
        let (authorization, cancelled) = (self.authorization.clone(), cancel.clone());
        // Ends by itself: every step above has a time limit.
        std::thread::spawn(move || {
            let send = || {
                let mut request = agent.post(format!("{home}{}", post.path));
                for (name, value) in &post.query {
                    request = request.query(name, value);
                }
                read(
                    request
                        .header("Authorization", authorization.as_str())
                        .header("Content-Type", &post.content_type)
                        .send(post.body.as_slice()),
                )
            };
            let result = send().or_else(|error| {
                if is_cut(&error) && !cancelled.is_cancelled() {
                    send()
                } else {
                    Err(error)
                }
            });
            let _ = tell.send(result);
        });
        loop {
            match answer.recv_timeout(NOTICE_CANCEL) {
                Ok(result) => {
                    cancel.check()?;
                    return result.map_err(|_| no_internet(self.service));
                }
                Err(mpsc::RecvTimeoutError::Timeout) => cancel.check()?,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(AppError::internal("Something went wrong. Try again."))
                }
            }
        }
    }
}

type Response = ureq::http::Response<ureq::Body>;

fn read(response: Result<Response, ureq::Error>) -> Result<Answer, ureq::Error> {
    let mut response = response?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .with_config()
        .limit(LONGEST_ANSWER)
        .read_to_vec()?;
    Ok(Answer {
        status,
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    })
}

/// The connection failed or broke off. A slow answer is not among these: the
/// service may be at work, and asking again would be paid twice.
fn is_cut(error: &ureq::Error) -> bool {
    matches!(
        error,
        ureq::Error::Io(_)
            | ureq::Error::ConnectionFailed
            | ureq::Error::HostNotFound
            | ureq::Error::Timeout(ureq::Timeout::Resolve | ureq::Timeout::Connect)
    )
}

fn no_internet(service: VoiceService) -> AppError {
    AppError::new(
        ErrorCode::Network,
        format!("{} could not be reached.", service.name()),
    )
    .with_action("Check your internet connection and try again, or choose On this Mac.")
}

pub fn wrong_key(service: VoiceService) -> AppError {
    let name = service.name();
    AppError::new(
        ErrorCode::PermissionDenied,
        format!("{name} did not accept your key."),
    )
    .with_action(format!(
        "Copy a key from your {name} account and save it in AI Models, under Speech."
    ))
}

pub fn no_credit(service: VoiceService) -> AppError {
    let name = service.name();
    AppError::new(
        ErrorCode::InvalidState,
        format!("Your {name} account has no credit left, or has reached its limit."),
    )
    .with_action(format!(
        "Look at the billing of your {name} account, or choose On this Mac."
    ))
}

pub fn not_allowed(service: VoiceService) -> AppError {
    let name = service.name();
    AppError::new(
        ErrorCode::PermissionDenied,
        format!("{name} does not let this key turn speech into words."),
    )
    .with_action(format!("Create another key in your {name} account."))
}

/// What the number alone says, for refusals without a clearer reason.
pub fn refused(service: VoiceService, status: u16) -> AppError {
    let name = service.name();
    // The number is all that is safe to keep of a refusal.
    log::warn!("{name} answered with status {status}");
    match status {
        401 => wrong_key(service),
        402 => no_credit(service),
        403 => not_allowed(service),
        429 => AppError::new(
            ErrorCode::Network,
            format!("{name} is getting too many requests from your account."),
        )
        .with_action("Wait a minute, then try again."),
        408 | 500.. => AppError::new(
            ErrorCode::Network,
            format!("{name} is not working at the moment."),
        )
        .with_action("Try again later, or choose On this Mac."),
        _ => AppError::new(
            ErrorCode::Internal,
            format!("{name} could not use this sound."),
        )
        .with_action("Try again, or choose On this Mac."),
    }
}

pub fn unreadable(service: VoiceService) -> AppError {
    AppError::new(
        ErrorCode::Internal,
        format!("{} gave an answer that can't be read.", service.name()),
    )
    .with_action("Try again, or choose On this Mac.")
}
