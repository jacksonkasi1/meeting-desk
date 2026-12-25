# Meeting Desk engineering rules

Offline macOS app for recording and transcribing confidential meetings. Read [docs/architecture.md](docs/architecture.md) before changing a crate boundary.

## Always

- Rust owns audio, encryption, storage, models and the queue. The frontend shows state and sends typed commands; it never receives raw audio.
- The app works with networking disabled. The only network code is the user-started model download in `md-inference` and the online services a person chose in `md-online`. `Settings.block_network` turns both off.
- Encrypt audio before it touches a disk. No WAV, temporary or cache file may hold application-managed audio, in tests' production paths either.
- Never log or put in an error: transcript text, meeting titles, participant names, key material, audio, or full paths.
- Models are catalogue data plus a runtime adapter. Outside `md-inference`, only the defaults in `Settings` may name a model.
- Every queue, buffer and channel has a stated bound. Never load a whole meeting's audio.
- No recording-duration limit.
- Show uncertainty. Never guess a speaker, invent words, or show progress that is not measured.
- Do not add a control until it works.
- New dependencies need a reason and a licence compatible with proprietary distribution. FluidVoice is GPLv3: study behaviour, never copy or translate its code. Handy is MIT: keep its notice in `THIRD_PARTY_NOTICES.md` when adapting code.
- Global mutable state needs a written justification.

## Style

- Small modules with one job. Comments say why, not what.
- Errors are `md_types::AppError` with a plain message and, when the user can act, an `action`.
- UI uses the tokens in `src/styles` and the components in `src/components/ui`. Both themes, keyboard access and visible focus are required.
- Regenerate `src/types/generated` with `pnpm types` after changing `crates/types`; never edit it by hand.

## Testing

- While developing, run only the tests for the module you changed. Fix causes; never weaken, skip or delete a failing check.
- Before calling work done: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `pnpm check`, then use the real application.
- Report skipped and hardware-dependent tests as pending, never as passed. Benchmarks state hardware, model, audio and settings.

## Interface

Follow [docs/design.md](docs/design.md): shared components, one folder per feature, logic apart from markup, no fixed style values, plain words.
