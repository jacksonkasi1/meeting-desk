# Development

## Setup

| Need | Notes |
|---|---|
| Apple Silicon Mac, macOS 14.2+ | Metal is used for speech recognition |
| Xcode command line tools | Full Xcode is not required |
| Rust 1.90+, Node 22.12+, pnpm | `package.json` names the pnpm version |
| CMake on `PATH` | Builds whisper.cpp and transcribe.cpp. `python3 -m venv tools && tools/bin/pip install cmake` avoids a system install |

The first build downloads the sherpa-onnx static library. For an offline build, set `SHERPA_ONNX_ARCHIVE_DIR` to a folder holding that archive, or `SHERPA_ONNX_LIB_DIR` to a folder holding the unpacked libraries.

Build without `OPENSSL_DIR`, `OPENSSL_LIB_DIR` and `OPENSSL_INCLUDE_DIR` set. SQLCipher would otherwise use OpenSSL instead of Apple's CommonCrypto. The `database_settings` test catches this.

## Run

```sh
pnpm tauri dev
```

This uses your real library folder and Keychain. To keep test data apart:

```sh
MEETING_DESK_DATA_DIR=/tmp/meeting-desk-dev pnpm tauri dev --features dev-harness
```

The harness keeps its keys in a plain file and lets a script operate the window, so never use it for real meetings. Release builds refuse to compile with it.

To work on the interface alone, with sample data in a browser:

```sh
pnpm dev --mode mock
```

Add `?scenario=<name>` to the address to see a special state, for example `recording`, `live`, `no-model` or `mic-denied`. `tests/ui/mock/state.ts` lists them all.

## Check

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm check
```

[Testing](testing.md) explains what each test covers and how to run those that need models or a microphone.

`pnpm types` regenerates the TypeScript types after a change in `crates/types`.

`.cargo/config.toml` makes the native code run on every Apple Silicon Mac. Without it, whisper.cpp is compiled for the processor of the Mac that builds it and crashes on older ones. After changing that file, run `cargo clean`.

After a dependency changes, run `python3 scripts/notices.py`. It writes `THIRD_PARTY_NOTICES.md`, which ships inside the app. It works offline from the packages already fetched by cargo and pnpm. It stops if a licence is not on its list of accepted ones, or if a licence text is missing. Decide such a case by hand before adding the licence to the list. The introduction is in `scripts/notices-header.md`.

## Build and install

```sh
pnpm build:app       # scripts/build-app.sh: checks the native library, builds the three workers and the app
```

The app and disk image are written to `target/release/bundle/`. Copy **Meeting Desk.app** to Applications.

Local builds are ad-hoc signed. macOS therefore blocks them on other Macs until opened from System Settings > Privacy & Security, and may ask again for Keychain, microphone and computer sound access after each rebuild. Distribution needs a Developer ID certificate (`APPLE_SIGNING_IDENTITY`) and notarisation.

## Where data lives

`~/Library/Application Support/com.meetingdesk.app`: the encrypted database, encrypted audio blocks and models. Models can be large. Audio can be moved to another folder in Settings.

Keys are in the Keychain under `com.meetingdesk.app`. A build signed with an application identifier uses the data protection Keychain. An ad-hoc build uses the login Keychain. Deleting the Keychain items makes all existing meetings unreadable.

## Release a version

1. Raise the version in `package.json`, `src-tauri/tauri.conf.json` and `Cargo.toml`. They must be the same.
2. Describe the changes in `CHANGELOG.md`, in words a user understands.
3. Run every automatic check in [Testing](testing.md), then `pnpm build:app`.
4. Commit, push, and tag the commit `v<version>`.
5. Publish: `gh release create v<version> Meeting-Desk-<version>.dmg --title "Meeting Desk <version>" --notes-file <notes>`. Copy the disk image to that name first. Give the SHA-256 of the disk image in the notes.
