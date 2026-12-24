//! Puts a request into the chat format of a model, which its file describes as
//! a Jinja template. Only marks for the two texts go through the template. The
//! caller puts the texts themselves in afterwards, so nothing in them is ever
//! read as part of the format.

use minijinja::syntax::SyntaxConfig;
use minijinja::{context, Environment, Error, ErrorKind};
use std::ffi::CString;

const INSTRUCTIONS: &str = "MDINSTRUCTIONS7F3A";
const MATERIAL: &str = "MDMATERIAL7F3A";

#[derive(Debug, PartialEq)]
pub enum Part {
    Format(String),
    Instructions,
    Material,
}

/// `None` when the template cannot carry both texts.
pub fn parts(template: &str, bos: &str, eos: &str) -> Option<Vec<Part>> {
    let system = [("system", INSTRUCTIONS), ("user", MATERIAL)];
    let folded = format!("{INSTRUCTIONS}\n\n{MATERIAL}");
    let user_only = [("user", folded.as_str())];
    // Some models have no system role, and say so or silently leave it out.
    let place = |messages| split(&render(template, bos, eos, messages).ok()?);
    place(&system).or_else(|| place(&user_only))
}

fn split(text: &str) -> Option<Vec<Part>> {
    let (before, rest) = text.split_once(INSTRUCTIONS)?;
    let (between, after) = rest.split_once(MATERIAL)?;
    if after.contains(MATERIAL) || [between, after].iter().any(|t| t.contains(INSTRUCTIONS)) {
        return None;
    }
    let mut after = after.to_owned();
    if after.trim_end().ends_with("<think>") {
        // Turned off by force where the template has no switch for it.
        after = format!("{}\n\n</think>\n\n", after.trim_end());
    }
    Some(vec![
        Part::Format(before.into()),
        Part::Instructions,
        Part::Format(between.into()),
        Part::Material,
        Part::Format(after),
    ])
}

fn render(
    template: &str,
    bos: &str,
    eos: &str,
    messages: &[(&str, &str)],
) -> Result<String, Error> {
    let mut jinja = Environment::new();
    // As the makers' own tools set it up.
    let mut syntax = SyntaxConfig::builder();
    syntax.trim_blocks(true).lstrip_blocks(true);
    jinja.set_syntax(syntax.build()?);
    jinja.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);
    jinja.add_function("raise_exception", |message: String| -> Result<(), Error> {
        Err(Error::new(ErrorKind::InvalidOperation, message))
    });
    jinja.add_function("strftime_now", |format: String| today(&format));
    let messages: Vec<_> = messages
        .iter()
        .map(|&(role, content)| context! { role, content })
        .collect();
    jinja.render_str(
        template,
        context! {
            messages,
            bos_token => bos,
            eos_token => eos,
            add_generation_prompt => true,
            // Thoughts take minutes and are not shown to anyone.
            enable_thinking => false,
            thinking => false,
        },
    )
}

/// Some templates tell the model the date.
fn today(format: &str) -> String {
    let Ok(format) = CString::new(format) else {
        return String::new();
    };
    let mut out = [0u8; 128];
    // SAFETY: `strftime` writes at most `out.len()` bytes and returns how many.
    let written = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut parts: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut parts).is_null() {
            return String::new();
        }
        libc::strftime(out.as_mut_ptr().cast(), out.len(), format.as_ptr(), &parts)
    };
    String::from_utf8_lossy(&out[..written]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(template: &str) -> String {
        let parts = parts(template, "<s>", "</s>").expect("both texts have a place");
        parts
            .iter()
            .map(|part| match part {
                Part::Format(text) => text.as_str(),
                Part::Instructions => "DO",
                Part::Material => "SAID",
            })
            .collect()
    }

    /// The templates of the listed models, as published in their files.
    #[test]
    fn listed_models_get_their_own_format_without_thinking() {
        let gemma = "<s><|turn>system\nDO<turn|>\n<|turn>user\nSAID<turn|>\n<|turn>model\n";
        assert_eq!(
            filled(include_str!("../tests/templates/gemma-4-12b.jinja")),
            format!("{gemma}<|channel>thought\n<channel|>")
        );
        assert_eq!(
            filled(include_str!("../tests/templates/gemma-4-e4b.jinja")),
            gemma
        );
        let qwen = "<|im_start|>system\nDO<|im_end|>\n<|im_start|>user\nSAID<|im_end|>\n\
                    <|im_start|>assistant\n<think>\n\n</think>\n\n";
        for template in [
            include_str!("../tests/templates/qwen3.5-9b.jinja"),
            include_str!("../tests/templates/qwen3.5-35b-a3b.jinja"),
        ] {
            assert_eq!(filled(template), qwen);
        }
        let mistral = "<s>[SYSTEM_PROMPT]DO[/SYSTEM_PROMPT][INST]SAID[/INST]";
        for template in [
            include_str!("../tests/templates/sarvam-m.jinja"),
            include_str!("../tests/templates/mistral-small-3.2-24b.jinja"),
            include_str!("../tests/templates/ministral-3-14b.jinja"),
        ] {
            assert_eq!(filled(template), mistral);
        }
        assert_eq!(
            filled(include_str!("../tests/templates/granite-4.2-8b.jinja")),
            qwen.replace("\n\n", "").to_owned()
        );
    }

    #[test]
    fn instructions_move_to_the_user_when_there_is_no_system_role() {
        let ignores = "{% for m in messages if m.role == 'user' %}[{{ m.content }}]{% endfor %}";
        assert_eq!(filled(ignores), "[DO\n\nSAID]");
        let refuses = "{% if messages[0].role == 'system' %}{{ raise_exception('no') }}\
                       {% endif %}[{{ messages[0].content }}]";
        assert_eq!(filled(refuses), "[DO\n\nSAID]");
    }

    #[test]
    fn thinking_that_cannot_be_switched_off_is_closed() {
        let always = "{% for m in messages %}{{ m.content }}|{% endfor %}<think>\n";
        assert_eq!(filled(always), "DO|SAID|<think>\n\n</think>\n\n");
    }

    #[test]
    fn templates_that_lose_or_repeat_a_text_are_refused() {
        for template in [
            "nothing",
            "{{ messages[0].content }}{{ messages[0].content }}",
            "{% broken",
        ] {
            assert_eq!(parts(template, "", ""), None, "{template}");
        }
    }
}
