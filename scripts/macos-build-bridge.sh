#!/usr/bin/env bash
# Xcode build phase of the macOS app: builds the Rust library of the app and puts it into
# the bundle's Frameworks folder, and the analysis program beside the app's executable.
# Needs Rust with the host target; Apple silicon only.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
library=libveltrunox_client_bridge.dylib

if [[ "${CONFIGURATION:-Debug}" == Debug ]]; then
  profile=debug flags=()
else
  profile=release flags=(--release)
fi
cargo build --manifest-path "$root/Cargo.toml" -p veltrunox-client-bridge ${flags[@]+"${flags[@]}"}

destination="$TARGET_BUILD_DIR/$FRAMEWORKS_FOLDER_PATH"
mkdir -p "$destination"
cp "${CARGO_TARGET_DIR:-$root/target}/$profile/$library" "$destination/$library"
install_name_tool -id "@rpath/$library" "$destination/$library"
codesign --force --sign "${EXPANDED_CODE_SIGN_IDENTITY:--}" "$destination/$library"

# The analysis program (ADR-018), which the embedded server looks for beside itself. Always
# optimised: it is far too slow else.
cargo build --manifest-path "$root/Cargo.toml" -p veltrunox-analyzer --release
programs="$TARGET_BUILD_DIR/$EXECUTABLE_FOLDER_PATH"
resources="$TARGET_BUILD_DIR/$UNLOCALIZED_RESOURCES_FOLDER_PATH"
sign() { codesign --force --sign "${EXPANDED_CODE_SIGN_IDENTITY:--}" "$1"; }
mkdir -p "$programs" "$resources"
cp "${CARGO_TARGET_DIR:-$root/target}/release/veltrunox-analyzer" "$programs/"
sign "$programs/veltrunox-analyzer"

# Data may not lie among the programs of a signed bundle; the program finds it by a link.
rm -rf "$resources/graphs" "$programs/graphs"
cp -R "$root/crates/analyzer/graphs" "$resources/graphs"
ln -s ../Resources/graphs "$programs/graphs"

# ONNX Runtime with its licences, as kept in target/onnxruntime/macos/.
runtime="$root/target/onnxruntime/macos"
rm -rf "$resources/onnxruntime" "$programs/libonnxruntime.dylib"
if [[ -f "$runtime/libonnxruntime.dylib" ]]; then
  cp "$runtime/libonnxruntime.dylib" "$programs/"
  sign "$programs/libonnxruntime.dylib"
  cp -R "$runtime/licenses" "$resources/onnxruntime"
else
  echo "warning: no ONNX Runtime in target/onnxruntime/macos; the application cannot split by itself"
fi

# The web app the server offers to browsers on the network (scripts/build-web.sh).
web="$TARGET_BUILD_DIR/$UNLOCALIZED_RESOURCES_FOLDER_PATH/web"
rm -rf "$web"
if [[ -f "$root/app/build/web/index.html" ]]; then
  cp -R "$root/app/build/web" "$web"
else
  echo "warning: no web app in app/build/web; browsers will get nothing"
fi
