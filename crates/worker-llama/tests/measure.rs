//! Measures a language model through the confined worker, to compare models:
//!
//! MD_MODEL=<file.gguf> cargo test --release -p md-worker-llama --test measure \
//!   -- --ignored --nocapture
//!
//! MD_TEXT=<file> replaces the sample conversation, MD_TASK=<file> the
//! instructions, MD_GRAMMAR=<file> adds a grammar, MD_MAX_TOKENS=<number>
//! changes the length allowed for the answer, MD_GPU=0 uses the processor.
//! The answer is printed, so do not use a confidential text.

mod support;

use md_types::*;
use std::path::Path;
use std::time::Instant;
use support::*;

const TASK: &str = "Summarise this meeting in at most five short points, in English. \
    Then list who has to do what, with the date if one was given.";
const TALK: &str = "\
Priya: Good morning. Let us start with the branch launch in Coimbatore.
Arun: The interiors are finished. The generator arrives on 14 January.
Priya: Then we can open on the 20th. Arun, please confirm that with the landlord by Friday.
Meena: विज्ञापन का बजट अभी मंजूर नहीं हुआ है। मुझे वित्त विभाग से सोमवार तक जवाब चाहिए।
Arun: அழைப்பிதழ்களை நான் அடுத்த வாரம் அனுப்புகிறேன்.
Priya: Good. We decided against the second billboard, it is too expensive.
";

#[test]
#[ignore = "measurement; needs MD_MODEL"]
fn measure() {
    let var = |name: &str| std::env::var(name).ok();
    let file = |name: &str| var(name).map(|path| std::fs::read_to_string(path).unwrap());
    let path = var("MD_MODEL").expect("MD_MODEL is the model file");
    let dir = tempfile::tempdir().unwrap();
    let manager = manager(dir.path());
    let info = manager.import(Path::new(&path)).unwrap();
    let id = info.descriptor.id;
    assert_eq!(info.descriptor.purpose, ModelPurpose::Summary);

    let gpu = var("MD_GPU").as_deref() != Some("0");
    let mut text = manager.text(&id, gpu).unwrap();
    let started = Instant::now();
    text.load().unwrap();
    let load = started.elapsed().as_secs_f32();
    println!(
        "== {} on the {}",
        info.descriptor.name,
        if gpu { "GPU" } else { "processor" }
    );
    println!(
        "   load {load:.1} s, context {} tokens",
        text.context_tokens()
    );

    let mut request = Prompt {
        instructions: file("MD_TASK").unwrap_or_else(|| TASK.into()),
        material: file("MD_TEXT").unwrap_or_else(|| TALK.into()),
        grammar: file("MD_GRAMMAR"),
        max_tokens: 1,
        pictures: vec![],
    };
    // The first request also compiles what the model needs of the GPU code.
    let _ = text.generate(&request, &never());
    let started = Instant::now();
    // One token is no answer, but it takes the whole prompt to get there.
    let _ = text.generate(&request, &never());
    let reading = started.elapsed().as_secs_f32();
    let mut count = |part: &str| text.count_tokens(part, &never()).unwrap();
    let given = count(&request.instructions) + count(&request.material);

    request.max_tokens = var("MD_MAX_TOKENS").map_or(1024, |n| n.parse().unwrap());
    let started = Instant::now();
    let answer = text.generate(&request, &never());
    let writing = started.elapsed().as_secs_f32() - reading;
    println!(
        "   prompt {given} tokens, {:.0} tokens/s | peak memory {:.2} GB",
        given as f32 / reading,
        manager.workers()[0].peak_memory_bytes as f32 / 1e9
    );
    let answer = answer.unwrap();
    let written = text.count_tokens(&answer, &never()).unwrap();
    println!(
        "   answer {written} tokens, {:.1} tokens/s\n\n{answer}",
        written as f32 / writing
    );
}
