use super::*;

const ADDRESS: &str = "1 Main Street, Chennai";
const SIGNATURE: &str = "Best regards,\nJackson";

fn settings() -> Settings {
    let shortcut = |say: &str, write: &str| VoiceShortcut {
        say: say.into(),
        write: write.into(),
    };
    let mut settings = Settings {
        voice_shortcuts: vec![
            shortcut("my office address", ADDRESS),
            shortcut("my address", "2 Lake Road"),
            shortcut("my signature", SIGNATURE),
            shortcut("signature", "J."),
            shortcut("bank details", "Exa Bank, um, account 0001 pizza emoji."),
        ],
        ..Settings::default()
    };
    settings.writing.send_by_voice = true;
    settings
}

fn written(said: &str) -> String {
    prepared(said, &settings()).finished(None).text.to_string()
}

fn all(cases: &[(&str, &str)]) {
    for (said, wanted) in cases {
        assert_eq!(written(said), *wanted, "said: {said}");
    }
}

#[test]
fn everything_works_together_in_one_dictation() {
    all(&[
        (
            "Hi Priya, please come to my office address tomorrow pizza emoji and call me, thanks my signature",
            "Hi Priya, please come to 1 Main Street, Chennai tomorrow 🍕 and call me, thanks Best regards,\nJackson",
        ),
        (
            "Point one tag Karthik about the budget. Point two send my office address to Asha rocket emoji. Then dinner.",
            "1. @Karthik about the budget.\n2. Send 1 Main Street, Chennai to Asha 🚀\n3. Dinner.",
        ),
        (
            "Uh, run slash deploy at four, no, five, then run slash test and send my address to Ravi. Send it.",
            "Run /deploy at five, then run /test and send 2 Lake Road to Ravi.",
        ),
        (
            "Fire emoji rocket emoji see main dot ts, tag main dot ts and paste my signature.",
            "🔥 🚀 see main dot ts, @main.ts and Best regards,\nJackson",
        ),
    ]);
}

#[test]
fn a_shortcut_fires_anywhere_and_as_often_as_it_is_said() {
    all(&[
        (
            "My office address is new, so use my office address.",
            "1 Main Street, Chennai is new, so use 1 Main Street, Chennai.",
        ),
        (
            "my address my signature",
            "2 Lake Road Best regards,\nJackson",
        ),
        (
            "My office address. We meet there. My signature.",
            "1 Main Street, Chennai. We meet there. Best regards,\nJackson",
        ),
        (
            "Go to my, office. Address now.",
            "Go to 1 Main Street, Chennai now.",
        ),
        (
            "Go to my uh office address now",
            "Go to 1 Main Street, Chennai now",
        ),
        ("Insert my address, please", "2 Lake Road, please"),
        ("Come and insert, my address!", "Come and 2 Lake Road!"),
        ("I changed my address", "I changed 2 Lake Road"),
        // What is put in ends with a sign.
        (
            "Here are the bank details. Thanks.",
            "Here are the Exa Bank, um, account 0001 pizza emoji. Thanks.",
        ),
        // Not a word more than what was stored.
        ("My office address.", ADDRESS),
        ("Uh, my office address, um.", ADDRESS),
    ]);
}

#[test]
fn one_word_is_no_shortcut_in_a_sentence() {
    all(&[
        ("Please check the signature.", "Please check the signature."),
        ("Signature and stamp.", "Signature and stamp."),
        ("Signature.", "J."),
        ("Thanks, insert signature", "Thanks, J."),
        ("Thanks. Paste signature.", "Thanks. J."),
    ]);
}

#[test]
fn other_words_are_no_shortcut() {
    for said in [
        "The office address is wrong.",
        "This is my office addresses list.",
        "Insert the page.",
        "My best address book.",
    ] {
        assert_eq!(written(said), said);
    }
}

fn improved(said: &str, change: impl Fn(&str) -> String) -> Dictated {
    let prepared = prepared(said, &settings());
    let new = prepared.to_improve().map(|text| {
        assert!(!text.contains("Main Street") && !text.contains("Jackson"));
        Zeroizing::new(change(text))
    });
    prepared.finished(new)
}

#[test]
fn a_model_never_sees_or_changes_a_stored_text() {
    let said = "he go to my office address and then my address my signature";
    let better = improved(said, |t| t.replace("he go", "He goes"));
    let end = "to 1 Main Street, Chennai and then 2 Lake Road Best regards,\nJackson";
    assert_eq!(*better.text, format!("He goes {end}"));
    assert_eq!(*better.spoken, format!("he go {end}"));
    // One is lost, twice there, or in another place.
    for change in [
        |t: &str| t.replace("Qxzaa", "somewhere"),
        |t: &str| t.replace("Qxzaa", "Qxzaa Qxzaa"),
        |t: &str| {
            t.replace("Qxzaa", "Q")
                .replace("Qxzab", "Qxzaa")
                .replace("Q ", "Qxzab ")
        },
    ] {
        assert_eq!(*improved(said, change).text, format!("he go {end}"));
    }
}

#[test]
fn what_is_right_already_goes_to_no_model() {
    let ask = |said| prepared(said, &settings()).to_improve().is_some();
    for said in [
        "My office address.",
        "My address, my signature.",
        "Slas Sdk chart",
        "Pizza emoji.",
        "Send it.",
        "",
    ] {
        assert!(!ask(said), "{said}");
    }
    assert!(ask("Go to my office address."));
}

#[test]
fn tags_commands_and_emoji_have_to_stay() {
    let said = "Hi, tag Karthik can you run slash deploy rocket emoji";
    let kept = "Hi, @Karthik, can you run /deploy 🚀?";
    assert_eq!(*improved(said, |_| kept.into()).text, kept);
    for lost in [
        "Hi, Karthik, can you run /deploy 🚀?",
        "Hi, @Karthik, run deploy 🚀.",
        "Hi, @Karthik, can you run /deploy?",
    ] {
        assert_ne!(*improved(said, |_| lost.into()).text, lost);
    }
}

#[test]
fn send_it_at_the_end_is_no_text() {
    let said = |said: &str| {
        let done = prepared(said, &settings()).finished(None);
        (done.text.to_string(), done.send)
    };
    for (heard, text) in [
        ("See you tomorrow. Send it.", "See you tomorrow."),
        ("See you tomorrow, send it", "See you tomorrow"),
        ("See you tomorrow send it.", "See you tomorrow"),
        ("Is it done? Send it!", "Is it done?"),
        ("Send it.", ""),
        ("My office address. Send it.", ADDRESS),
        ("Slash clear. Send it.", "/clear"),
        ("That is for you. Send it.", "That is for you."),
    ] {
        assert_eq!(said(heard), (text.to_owned(), true), "{heard}");
    }
    for heard in [
        "Send it to Priya.",
        "I will send it.",
        "Please send it.",
        "Check it and send it.",
        "Did Asha send it?",
        "When you have the file, send it.",
        "If it is ready send it.",
        "Write the report, then send it.",
        "Point one, write it. Point two, send it.",
        "He did not send it.",
        "You resend it.",
        "",
    ] {
        assert!(!said(heard).1, "{heard}");
    }
    let off = prepared("See you. Send it.", &Settings::default()).finished(None);
    assert!(!off.send && off.text.ends_with("Send it."));
}

#[test]
fn a_text_is_not_shown_in_debug_output() {
    let done = prepared("marker", &settings()).finished(None);
    assert!(!format!("{done:?}").contains("marker"));
}

#[test]
fn a_correction_needs_no_other_english_word() {
    all(&[(
        "Let's meet on Monday, sorry, Tuesday at five.",
        "Let's meet on Tuesday at five.",
    )]);
}

#[test]
fn everything_is_sent_if_a_person_wants_that() {
    let mut settings = settings();
    settings.writing.send_by_voice = false;
    let sent = |said: &str, settings: &Settings| {
        let done = prepared(said, settings).finished(None);
        (done.text.to_string(), done.send)
    };
    assert!(!sent("I will be late.", &settings).1);
    settings.writing.auto_send = true;
    let late = ("I will be late.".to_owned(), true);
    assert_eq!(sent("I will be late.", &settings), late);
    assert_eq!(sent("I will be late. Send it.", &settings), late);
    assert_eq!(sent("", &settings), (String::new(), false));
    assert_eq!(sent("Uh", &settings).1, !sent("Uh", &settings).0.is_empty());
}

#[test]
fn what_questions_are_about_is_bold_only_where_an_app_shows_it() {
    let said = "About the dashboard, what changes are being made? Regarding the login, is anything still pending? Can I connect my Outlook to the new account now?";
    let plain = "- The dashboard: What changes are being made?\n- The login: Is anything still pending?\n- Can I connect my Outlook to the new account now?";
    let bold = "- **The dashboard:** What changes are being made?\n- **The login:** Is anything still pending?\n- Can I connect my Outlook to the new account now?";
    let done = |app| {
        prepared(said, &Settings::default())
            .finished(None)
            .shown_in(app)
    };
    assert_eq!(&**done(None).text, plain);
    assert_eq!(&**done(Some("com.apple.TextEdit")).text, plain);
    let shown = done(Some("com.hnc.Discord"));
    assert_eq!((&**shown.text, &**shown.spoken), (bold, plain));
    // Typed again somewhere else, the signs do not come along.
    assert_eq!(&**again_in(bold, Some("com.apple.TextEdit")), plain);
    assert_eq!(&**again_in(bold, Some("com.hnc.Discord")), bold);
    // One name alone, a list of other things and a text with a colon stay.
    for text in [
        "- The dashboard: What changed?\n- Can I connect my Outlook now?",
        "1. Note: call Asha\n2. Note: pay the rent",
        "The plan: who calls? The rest: who pays?",
    ] {
        assert_eq!(markup::with_bold_names(text), text);
    }
}
