//! Sends one made-up question to each app that is ready. This uses a little of
//! the person's allowance, so run it only when they agree.

use md_types::*;
use std::time::Instant;

fn main() {
    let prompt = Prompt {
        instructions: "Answer the question from the meeting in one short sentence.".into(),
        material: "Meeting:\nMeena: The rent is 900 rupees, due on Friday.\n\n\
                   Question: When is the rent due?"
            .into(),
        grammar: None,
        max_tokens: 100,
        pictures: vec![],
    };
    for info in md_online::apps() {
        let Some(model) = info.models.first() else {
            println!("{:?}: {:?}", info.app, info.state);
            continue;
        };
        let began = Instant::now();
        let mut updates = 0;
        let answer = md_online::provider(model).and_then(|mut provider| {
            provider.generate_live(&prompt, &mut |_| updates += 1, &CancelToken::default())
        });
        let seconds = began.elapsed().as_secs_f32();
        println!(
            "{}: {answer:?} in {seconds:.1} s, {updates} updates",
            model.name
        );
    }
}
