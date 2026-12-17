#!/bin/sh
# Builds "Web Screenshot.app": the SwiftUI front end with the Rust capture backend inside.
# Needs Xcode (Swift 6.2+), Rust (cargo) and pnpm. Output: macos/build/Web Screenshot.app
set -eu
cd "$(dirname "$0")"
HERE=$(pwd)
ROOT=$(cd .. && pwd)
APP="$HERE/build/Web Screenshot.app"

echo "==> Web UI (embedded in the backend binary)"
(cd "$ROOT/web" && pnpm install --frozen-lockfile && pnpm build)

echo "==> Rust backend"
(cd "$ROOT" && cargo build --release --locked)

echo "==> SwiftUI app"
swift build -c release
BIN=$(swift build -c release --show-bin-path)

echo "==> Bundle"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp Support/Info.plist "$APP/Contents/Info.plist"
cp "$BIN/WebScreenshot" "$APP/Contents/MacOS/WebScreenshot"
cp "${BACKEND:-$ROOT/target/release/web-screenshot}" "$APP/Contents/MacOS/web-screenshot-backend"

# The Icon Composer icon: Assets.car for macOS 26 (Liquid Glass), plus AppIcon.icns.
# actool resolves relative paths oddly, so give it absolute ones.
xcrun actool "$HERE/Support/AppIcon.icon" --compile "$APP/Contents/Resources" --app-icon AppIcon \
  --platform macosx --minimum-deployment-target 26.0 --target-device mac \
  --output-partial-info-plist "$HERE/build/icon-info.plist" --enable-on-demand-resources NO >/dev/null

# Ad-hoc signature so Gatekeeper lets the local build run.
codesign --force --deep --sign - "$APP"
echo "Built $APP"
