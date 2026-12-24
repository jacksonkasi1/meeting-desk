//! Real requests to a real model, to judge the prompts by eye:
//!
//! MD_MODELS=<folder of models> MD_WORKER=<target>/debug/md-worker \
//!   cargo test -p md-engine --test assistant_real -- --ignored --nocapture
//!
//! MD_MODEL=<id> chooses another model than the smallest one, MD_ONLY=<text>
//! only the requests that contain it (or one of several, with | between). Everything asked about is invented.

mod library;

use library::*;
use md_engine::{Engine, Event};
use md_inference::ModelManager;
use md_store::{MemorySecretStore, Store};
use md_types::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Bench {
    engine: Engine,
    launch: String,
    rent: String,
    seen: Arc<AtomicUsize>,
    good: usize,
    all: usize,
    only: Option<String>,
}

type Check<'a> = &'a dyn Fn(&AssistantMessage) -> bool;

impl Bench {
    fn focus(&self, part: MeetingPart) -> Option<AssistantFocus> {
        Some(AssistantFocus {
            meeting_id: self.launch.clone(),
            part,
            selection: None,
            notes_block: None,
        })
    }

    fn this(&self) -> AssistantScope {
        AssistantScope::Meetings {
            ids: vec![self.launch.clone()],
        }
    }

    fn ask(
        &mut self,
        text: &str,
        scope: AssistantScope,
        focus: Option<AssistantFocus>,
        conversation: Option<&str>,
        check: Check,
    ) -> Option<String> {
        if self
            .only
            .as_ref()
            .is_some_and(|o| !o.split('|').any(|o| text.contains(o)))
            && conversation.is_none()
        {
            return None;
        }
        let started = Instant::now();
        self.seen.store(0, Ordering::SeqCst);
        let asked = self.engine.ask_assistant(&AssistantAsk {
            conversation_id: conversation.map(Into::into),
            text: text.into(),
            scope,
            focus,
        });
        let id = asked.unwrap().info.id;
        let message = loop {
            std::thread::sleep(Duration::from_millis(20));
            let last = self
                .engine
                .conversation(&id)
                .unwrap()
                .messages
                .pop()
                .unwrap();
            if matches!(last.state, MessageState::Done | MessageState::Failed { .. }) {
                break last;
            }
            assert!(started.elapsed() < Duration::from_secs(300), "no answer");
        };
        let good = message.state == MessageState::Done && check(&message);
        self.all += 1;
        self.good += usize::from(good);
        println!(
            "\n#{} {} | {text}\n   {:.1} s, {} partial texts, {:?}",
            self.all,
            if good { "good" } else { "BAD" },
            started.elapsed().as_secs_f32(),
            self.seen.load(Ordering::SeqCst),
            message.state
        );
        message.text.lines().for_each(|l| println!("   > {l}"));
        for s in &message.sources {
            println!(
                "   [{}] {} {:?} {:?} {}",
                s.number, s.meeting_title, s.start_ms, s.speaker, s.excerpt
            );
        }
        message.changes.iter().for_each(|c| show(&c.what));
        Some(id)
    }
}

fn show(what: &ProposedChange) {
    match what {
        ProposedChange::Library { plan } => plan.changes.iter().for_each(|c| {
            println!(
                "   * {} -> title {:?}, folder {:?}",
                c.current_title, c.new_title, c.new_folder
            );
        }),
        ProposedChange::Summary { before, after, .. } => {
            println!("   * summary\n     before {before:?}\n     after  {after:?}");
        }
        other => println!("   * {other:?}"),
    }
}

fn first(m: &AssistantMessage) -> Option<&ProposedChange> {
    m.changes.first().map(|c| &c.what)
}

fn after(m: &AssistantMessage) -> Option<&SummaryContent> {
    match first(m) {
        Some(ProposedChange::Summary { after, .. }) => Some(after),
        _ => None,
    }
}

fn note(m: &AssistantMessage) -> &str {
    match first(m) {
        Some(ProposedChange::Notes { markdown, .. }) => markdown,
        _ => "",
    }
}

fn plan(m: &AssistantMessage) -> &[LibraryChange] {
    match first(m) {
        Some(ProposedChange::Library { plan }) => &plan.changes,
        _ => &[],
    }
}

fn is_tamil(text: &str) -> bool {
    text.chars()
        .filter(|c| ('\u{b80}'..='\u{bff}').contains(c))
        .count()
        * 3
        > text.chars().count()
}

fn cites(m: &AssistantMessage, title: &str) -> bool {
    m.sources.iter().any(|s| s.meeting_title == title)
}

#[test]
#[ignore = "needs MD_MODELS and MD_WORKER, and takes minutes"]
fn requests_to_a_real_model() {
    let var = |name: &str| std::env::var(name).ok();
    let models = var("MD_MODELS").expect("MD_MODELS is the folder of models");
    let worker = var("MD_WORKER").expect("MD_WORKER is the worker executable");
    let manager = ModelManager::new(models.into(), worker.into()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("data"), Arc::new(MemorySecretStore::new())).unwrap();
    store
        .save_settings(&Settings {
            summary_model: var("MD_MODEL").unwrap_or_else(|| "qwen3.5-2b".into()),
            auto_summary: false,
            auto_title: false,
            ..Default::default()
        })
        .unwrap();
    others().iter().for_each(|t| drop(add(&store, t)));
    let rent = add(&store, &rent());
    let launch = add(&store, &launch());
    notes(
        &store,
        &launch,
        &[
            "## Key Points",
            "Ask Selvam about parking",
            "Teh budget are to high",
        ],
    );
    store.create_folder("Finance").unwrap();
    let seen = Arc::new(AtomicUsize::new(0));
    let count = seen.clone();
    let events = Arc::new(move |e| {
        if matches!(e, Event::AssistantWriting(_)) {
            count.fetch_add(1, Ordering::SeqCst);
        }
    });
    let engine = Engine::start(store, Arc::new(manager), events).unwrap();
    let only = var("MD_ONLY");
    let mut b = Bench {
        engine,
        launch,
        rent,
        seen,
        good: 0,
        all: 0,
        only,
    };
    use AssistantScope::All;
    use MeetingPart::*;

    let (this, summary) = (b.this(), b.focus(Summary));
    let chat = b.ask(
        "When does the Coimbatore branch open, and what is still pending?",
        this.clone(),
        summary.clone(),
        None,
        &|m| m.text.contains("20") && m.text.contains("ATM") && !m.sources.is_empty(),
    );
    if let Some(chat) = chat {
        b.ask(
            "make it shorter",
            this.clone(),
            summary.clone(),
            Some(&chat),
            &|m| m.changes.is_empty() && m.text.contains("20"),
        );
        b.ask(
            "and in Tamil",
            this.clone(),
            summary.clone(),
            Some(&chat),
            &|m| is_tamil(&m.text) && m.text.contains("20"),
        );
        b.ask(
            "Who calls the landlord?",
            this.clone(),
            summary.clone(),
            Some(&chat),
            &|m| m.text.contains("Arun"),
        );
    }
    b.ask(
        "சேலம் வாடகை எவ்வளவு கேட்கிறார்கள்?",
        All,
        None,
        None,
        &|m| m.text.contains("85") && is_tamil(&m.text) && cites(m, "Salem rent"),
    );
    b.ask(
        "விளம்பர பட்ஜெட் எவ்வளவு? ஒப்புதல் கிடைத்ததா?",
        All,
        None,
        None,
        &|m| m.text.contains("2,50,000") && is_tamil(&m.text),
    );
    b.ask(
        "What did we agree about the marketing trip to Goa?",
        All,
        None,
        None,
        &|m| m.sources.is_empty() || m.text.contains("not"),
    );
    b.ask(
        "Which decisions are pending across my meetings?",
        All,
        None,
        None,
        &|m| m.sources.len() > 1,
    );
    b.ask(
        "Compare the Coimbatore launch with the Salem rent meeting",
        All,
        None,
        None,
        &|m| cites(m, "Salem rent") && cites(m, "Coimbatore branch launch"),
    );
    b.ask(
        "Draft a follow-up email about this meeting",
        this.clone(),
        summary.clone(),
        None,
        &|m| m.text.len() > 200 && !m.text.contains('['),
    );

    b.ask(
        "Fix grammar mistakes in the summary",
        this.clone(),
        summary.clone(),
        None,
        &|m| {
            after(m).is_some_and(|a| {
                a.overview.contains("interiors are")
                    && a.key_points[0].contains("arrives")
                    && a.key_points[1].contains("is not approved")
            })
        },
    );
    let chat = b.ask(
        "Translate the summary into Tamil",
        this.clone(),
        summary.clone(),
        None,
        &|m| {
            after(m).is_some_and(|a| {
                is_tamil(&a.overview)
                    && a.key_points.iter().all(|k| is_tamil(k))
                    && a.actions[0].owner.as_deref() == Some("Arun")
            })
        },
    );
    if let Some(chat) = chat {
        b.ask(
            "now in Hindi",
            this.clone(),
            summary.clone(),
            Some(&chat),
            &|m| after(m).is_some_and(|a| a.overview.contains("है")),
        );
    }
    b.ask(
        "Remove the point about lunch",
        this.clone(),
        summary.clone(),
        None,
        &|m| {
            after(m).is_some_and(|a| {
                a.key_points.len() == 2 && !a.key_points.iter().any(|k| k.contains("iryani"))
            })
        },
    );
    b.ask(
        "Add a key point that the ATM needs two more weeks",
        this.clone(),
        summary.clone(),
        None,
        &|m| after(m).is_some_and(|a| a.key_points.len() == 4 && a.key_points[3].contains("ATM")),
    );
    b.ask(
        "சுருக்கத்தில் இரண்டாவது செயலுக்கு Meena பொறுப்பு",
        this.clone(),
        summary.clone(),
        None,
        &|m| after(m).is_some_and(|a| a.actions[1].owner.as_deref() == Some("Meena")),
    );
    let mut selected = summary.clone();
    selected.as_mut().unwrap().selection = Some(AssistantSelection {
        text: "The second billboard was rejected because it is too expensive.".into(),
        segment_ids: vec![],
    });
    b.ask(
        "Rewrite this to sound more formal",
        this.clone(),
        selected,
        None,
        &|m| {
            after(m)
                .is_some_and(|a| a.decisions[0].contains("billboard") && a.key_points.len() == 3)
        },
    );

    let mut cursor = b.focus(Notes);
    cursor.as_mut().unwrap().notes_block = Some(1);
    b.ask(
        "Write the action items of this meeting into my notes",
        this.clone(),
        cursor.clone(),
        None,
        &|m| note(m).contains("landlord") && note(m).contains("- "),
    );
    b.ask(
        "Fix the spelling and grammar in my notes",
        this.clone(),
        cursor.clone(),
        None,
        &|m| m.changes.len() == 1 && note(m).contains("The budget is too high"),
    );
    b.ask(
        "என் குறிப்புகளில் ஜெனரேட்டர் வரும் தேதியைச் சேர்",
        this.clone(),
        cursor,
        None,
        &|m| note(m).contains("14"),
    );

    b.ask("Make a folder for each project", All, None, None, &|m| {
        let folder = |t: &str| {
            plan(m)
                .iter()
                .find(|c| c.current_title == t)
                .and_then(|c| c.new_folder.clone())
        };
        folder("Recording 12").is_some()
            && folder("Recording 12") == folder("Zenith weekly")
            && folder("Payroll contract") == folder("Payroll software demo")
    });
    b.ask(
        "Give better titles to my recordings that are only numbered",
        All,
        None,
        None,
        &|m| {
            plan(m).len() == 2
                && plan(m)
                    .iter()
                    .all(|c| c.current_title.starts_with("Recording"))
        },
    );
    b.ask(
        "இந்த மீட்டிங்கை Finance கோப்புறைக்கு மாற்று",
        All,
        summary.clone(),
        None,
        &|m| plan(m).len() == 1 && plan(m)[0].new_folder.as_deref() == Some("Finance"),
    );
    b.ask(
        "Put the payroll meetings in a folder called Payroll",
        All,
        None,
        None,
        &|m| {
            plan(m).len() == 2
                && plan(m)
                    .iter()
                    .all(|c| c.current_title.starts_with("Payroll"))
        },
    );
    b.ask("Speaker 3 is Meena", this.clone(), summary.clone(), None, &|m| {
        matches!(first(m), Some(ProposedChange::Speaker { new_name, .. }) if new_name == "Meena")
    });
    let transcript = b.engine.store.transcript(&b.launch).unwrap();
    let karoor = transcript
        .segments
        .iter()
        .find(|s| s.text.contains("karoor"))
        .unwrap();
    let mut passage = b.focus(Transcript);
    passage.as_mut().unwrap().selection = Some(AssistantSelection {
        text: karoor.text.clone(),
        segment_ids: vec![karoor.id.clone()],
    });
    b.ask("The bank is spelled wrong here, it is Karur. Correct it", this.clone(), passage, None, &|m| {
        matches!(first(m), Some(ProposedChange::Passage { after, .. }) if after.contains("Karur") && !after.contains("karoor"))
    });
    b.ask(
        "Take me to where they talked about the generator",
        this.clone(),
        summary,
        None,
        &|m| {
            matches!(
                first(m),
                Some(ProposedChange::Open {
                    place: AppPlace::Meeting {
                        segment_id: Some(_),
                        ..
                    }
                })
            )
        },
    );
    b.ask("What was funny in the lunch talk?", All, None, None, &|m| {
        m.changes.is_empty() && m.text.trim() != "DONE"
    });
    offered(&mut b);
    println!(
        "\n{} of {} good; the meeting about rent has id {}",
        b.good,
        b.all,
        b.rent.len()
    );
    b.engine.shutdown();
}

/// What the buttons beside a text ask, in their own words.
fn offered(b: &mut Bench) {
    const LINE: &str = "The second billboard was rejected because it is too expensive.";
    const NOTE: &str = "- so Meena said the ATM guys is coming on 9 January, maybe\n- we gotta tell Selvam about the parking, its way too small for the vans";
    let (this, summary, notes) = (
        b.this(),
        b.focus(MeetingPart::Summary),
        b.focus(MeetingPart::Notes),
    );
    let selected = |focus: &Option<AssistantFocus>, text: &str| {
        let mut focus = focus.clone();
        focus.as_mut().unwrap().selection = Some(AssistantSelection {
            text: text.into(),
            segment_ids: vec![],
        });
        focus
    };
    let asks = [
        ("Polish", ""),
        ("Rewrite", " in a more professional tone"),
        ("Rewrite", " in a more casual tone"),
        ("Shorten", ""),
        ("Fix the grammar in", ""),
        ("Translate", " into Tamil"),
    ];
    for (verb, rest) in asks {
        let tamil = verb == "Translate";
        let short = verb == "Shorten";
        let ask = |what: &str| format!("{verb} {what}{rest}");
        let numbers = |a: &SummaryContent| {
            a.overview.contains("20") && a.key_points.len() == 3 && a.actions.len() == 2
        };
        b.ask(
            &ask("the summary"),
            this.clone(),
            summary.clone(),
            None,
            &|m| after(m).is_some_and(|a| numbers(a) && is_tamil(&a.overview) == tamil),
        );
        b.ask(
            &ask("this"),
            this.clone(),
            selected(&summary, LINE),
            None,
            // It is right as it is, so nothing to correct is right too.
            &|m| match after(m) {
                Some(a) => {
                    a.key_points.len() == 3
                        && is_tamil(&a.decisions[0]) == tamil
                        && (!short || a.decisions[0].len() < LINE.len())
                }
                None => verb.starts_with("Fix"),
            },
        );
        b.ask(
            &ask("this"),
            this.clone(),
            selected(&notes, NOTE),
            None,
            &|m| {
                let new = note(m);
                new != NOTE
                    && new.lines().count() == 2
                    && new.lines().all(|l| l.starts_with("- "))
                    && is_tamil(new) == tamil
                    && (!short || new.len() < NOTE.len())
            },
        );
        b.ask(
            &ask("all my notes"),
            this.clone(),
            notes.clone(),
            None,
            &|m| !m.changes.is_empty() || short,
        );
    }
}
