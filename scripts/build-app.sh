#!/bin/sh
# Builds the macOS app with all model workers inside.
#
#   scripts/build-app.sh          release disk image
#   scripts/build-app.sh --test   debug app for tests/e2e; never distribute it
set -eu
cd "$(dirname "$0")/.."
target=aarch64-apple-darwin

# The build script of sherpa-onnx-sys downloads this library without checking
# it, and it ends up inside the app. The checksum is the publisher's.
archive=sherpa-onnx-v2.0.4-osx-arm64-static-lib.tar.bz2
sum=9ad41dac6b0dec78a6750a494eb596c9eadce91e0f232bfe1b361b1ced7cd25e
vendor=target/vendor
mkdir -p "$vendor"
if [ ! -f "$vendor/$archive" ]; then
  curl -fL -o "$vendor/$archive.part" \
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/$archive"
  mv "$vendor/$archive.part" "$vendor/$archive"
fi
for copy in "$vendor/$archive" "target/sherpa-onnx-prebuilt/$archive"; do
  [ -f "$copy" ] || continue
  echo "$sum  $copy" | shasum -a 256 -c - || {
    echo "Delete $copy and its unpacked folder, then build again." >&2
    exit 1
  }
done
export SHERPA_ONNX_ARCHIVE_DIR="$PWD/$vendor"

# Programs name their source files in messages. The folders of whoever builds
# the app are nobody else's business.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
export RUSTFLAGS="--remap-path-prefix=$HOME=/home --remap-path-prefix=$cargo_home=/cargo --remap-path-prefix=$PWD=/src"
private="-ffile-prefix-map=$HOME=/home -ffile-prefix-map=$cargo_home=/cargo -ffile-prefix-map=$PWD=/src"
export CFLAGS="$private" CXXFLAGS="$private"

# whisper.cpp, transcribe.cpp and llama.cpp each contain ggml, so they cannot
# share a program. These workers sit beside the app's own executable.
cargo build --release -p md-worker-gguf
cargo build --release -p md-worker-llama

# What AI apps start to reach the running app. It holds no code of the app.
cargo build --release -p md-ai-apps --bin meeting-desk-mcp

# The engine for FluidVoice's own formats, at the version Package.resolved
# pins. Its GPU code is compiled on each Mac, so the source travels along.
swift build --package-path native/fluid -c release --scratch-path target/fluid \
  --force-resolved-versions -Xswiftc -file-prefix-map -Xswiftc "$PWD=/src"
fluid=$(swift build --package-path native/fluid -c release --scratch-path target/fluid --show-bin-path)
MD_FLUID_LIB_DIR="$fluid" cargo build --release -p md-worker-fluid

# Code compiled for this Mac's own processor would crash on older ones.
if grep -rlq --include=CMakeCache.txt "GGML_NATIVE:BOOL=ON" target/release/build; then
  echo "Native code was built for this Mac only. Run 'cargo clean', then build again." >&2
  exit 1
fi
mkdir -p target/workers
for worker in md-worker-gguf md-worker-llama md-worker-fluid meeting-desk-mcp; do
  cp "target/release/$worker" "target/workers/$worker-$target"
done
kernels=FluidAudio_CohereV2Metal.bundle
rm -rf "target/workers/$kernels"
cp -R "$fluid/$kernels" target/workers/

for worker in md-worker-gguf md-worker-llama md-worker-fluid meeting-desk-mcp; do
  if strings -a "target/release/$worker" | grep -q "$HOME/"; then
    echo "$worker contains a folder of this Mac." >&2
    exit 1
  fi
done

config='{"bundle":{"externalBin":["../target/workers/md-worker-gguf","../target/workers/md-worker-llama","../target/workers/md-worker-fluid","../target/workers/meeting-desk-mcp"],"resources":{"../THIRD_PARTY_NOTICES.md":"THIRD_PARTY_NOTICES.md","../target/workers/FluidAudio_CohereV2Metal.bundle":"FluidAudio_CohereV2Metal.bundle"}}}'
if [ "${1:-}" = "--test" ]; then
  # Its own identity, or it would share the layout and theme of the installed app.
  exec pnpm tauri build --debug --bundles app --features dev-harness --config "$config" \
    --config '{"identifier":"com.meetingdesk.test"}'
fi
# Only the disk image is kept. A second app on this Mac would show up beside
# the installed one in Spotlight and the launcher.
exec pnpm tauri build --bundles dmg --config "$config"
